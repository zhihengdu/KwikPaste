//! 文本规则按设置修订编译，匹配时只借用文本，既不执行内容也不保留输入。
mod detect;
#[cfg(test)]
mod lite_tests;
use crate::settings::{Clipboard, Language};
pub use detect::{Detector, CATALOG, COMMANDS};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    ops::Range,
    sync::{Arc, OnceLock},
};

pub const MAX_CUSTOM_RULES: usize = 100;
pub const MAX_PATTERN_CHARS: usize = 500;
const SIZE_LIMIT: usize = 1024 * 1024;
const REGEX_INPUT_LIMIT: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RuleAction {
    #[default]
    Snippet,
    Sensitive,
    Ignore,
    Include,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MatchMode {
    /// 仅为没有 mode 的已发布正则保留断言等扩展语法。
    #[default]
    LegacyRegex,
    Regex,
    Exact,
    Contains,
    Prefix,
    Suffix,
    Detect,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct IdOptions {
    pub min: usize,
    pub max: usize,
    pub letter: bool,
    pub digit: bool,
    pub dash: bool,
}
impl Default for IdOptions {
    fn default() -> Self {
        Self {
            min: 3,
            max: 128,
            letter: true,
            digit: true,
            dash: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomRule {
    pub id: String,
    pub name: String,
    pub pattern: String,
    pub action: RuleAction,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub mode: MatchMode,
    #[serde(default = "default_priority")]
    pub priority: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<Detector>,
    #[serde(default, skip_serializing_if = "default_options")]
    pub id_options: IdOptions,
}
fn enabled_by_default() -> bool {
    true
}
fn default_priority() -> u16 {
    100
}
fn default_options(options: &IdOptions) -> bool {
    *options == IdOptions::default()
}

impl CustomRule {
    pub fn custom(id: String, name: String, pattern: String, action: RuleAction) -> Self {
        Self {
            id,
            name,
            pattern,
            action,
            enabled: true,
            description: String::new(),
            mode: MatchMode::Regex,
            priority: default_priority(),
            builtin: None,
            id_options: IdOptions::default(),
        }
    }

    /// 兜底规则永远排最后；其余同优先级按原有顺序，不依赖哈希表的迭代顺序。
    fn order(&self) -> (bool, u16) {
        (self.builtin == Some(Detector::Text), self.priority)
    }

    /// 先检查身份、长度、模式和参数，禁用项在启动时不触发正则编译。
    fn check_fields(&self) -> Result<(), RuleError> {
        if self.id.trim().is_empty()
            || self
                .builtin
                .is_some_and(|kind| self.id != format!("lite:{}", kind.key()))
        {
            return Err(RuleError::Identity);
        }
        if self.name.trim().is_empty() {
            return Err(RuleError::Name);
        }
        if self.pattern.chars().take(MAX_PATTERN_CHARS + 1).count() > MAX_PATTERN_CHARS {
            return Err(RuleError::TooLong);
        }
        if self.pattern.is_empty() {
            return Err(RuleError::Empty);
        }
        if self.mode == MatchMode::Detect {
            let Some(kind) = self.builtin else {
                return Err(RuleError::Invalid);
            };
            if kind == Detector::UserId
                && !(1 <= self.id_options.min
                    && self.id_options.min <= self.id_options.max
                    && self.id_options.max <= 4096)
            {
                return Err(RuleError::Length);
            }
            if kind == Detector::Command && self.pattern.trim().is_empty() {
                return Err(RuleError::Empty);
            }
        }
        Ok(())
    }
}

/// 存储中只有自定义规则和改过的内置项。新增内置规则无需重写旧文件；重置即移除对应覆盖项。
pub fn effective_rules(saved: &[CustomRule]) -> Vec<CustomRule> {
    let mut rules = saved.to_vec();
    for (index, &(kind, key)) in CATALOG.iter().enumerate() {
        let id = format!("lite:{key}");
        if saved.iter().any(|r| r.id == id) {
            continue;
        }
        let pattern = if kind == Detector::Command {
            COMMANDS
        } else {
            key
        };
        let mut rule = CustomRule::custom(id, key.into(), pattern.into(), RuleAction::Include);
        rule.builtin = Some(kind);
        rule.mode = MatchMode::Detect;
        rule.priority = 1000 + index as u16;
        rules.push(rule);
    }
    rules.sort_by_key(CustomRule::order);
    rules
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleError {
    TooMany,
    Identity,
    Name,
    TooLong,
    Invalid,
    Empty,
    Length,
    Priority,
    TestLimit,
}
impl RuleError {
    pub fn message(self, language: Language) -> &'static str {
        crate::i18n::custom_rules::message(language, self)
    }
}

#[derive(Debug)]
enum RulePattern {
    Plain(Regex),
    Fancy(fancy_regex::Regex),
    Literal,
    Detector(Detector),
}

/// 新正则只接受线性引擎。只有已发布配置才走有界回溯的兼容路径。
fn compile_pattern(pattern: &str, legacy: bool) -> Result<RulePattern, RuleError> {
    if pattern.chars().take(MAX_PATTERN_CHARS + 1).count() > MAX_PATTERN_CHARS {
        return Err(RuleError::TooLong);
    }
    let result = match RegexBuilder::new(pattern)
        .size_limit(SIZE_LIMIT)
        .dfa_size_limit(SIZE_LIMIT)
        .build()
    {
        Ok(regex) => RulePattern::Plain(regex),
        Err(_) if legacy => RulePattern::Fancy(
            fancy_regex::RegexBuilder::new(pattern)
                .delegate_size_limit(SIZE_LIMIT)
                .backtrack_limit(10_000_000)
                .build()
                .map_err(|_| RuleError::Invalid)?,
        ),
        Err(_) => return Err(RuleError::Invalid),
    };
    if result.regex_match("").unwrap_or(true) {
        return Err(RuleError::Empty);
    }
    Ok(result)
}

impl RulePattern {
    fn regex_match(&self, text: &str) -> Option<bool> {
        match self {
            Self::Plain(r) => Some(r.is_match(text)),
            Self::Fancy(r) => r.is_match(text).ok(),
            _ => None,
        }
    }

    fn build(rule: &CustomRule) -> Result<Self, RuleError> {
        rule.check_fields()?;
        match rule.mode {
            MatchMode::LegacyRegex | MatchMode::Regex => {
                compile_pattern(&rule.pattern, rule.mode == MatchMode::LegacyRegex)
            }
            MatchMode::Detect => rule.builtin.map(Self::Detector).ok_or(RuleError::Invalid),
            _ => Ok(Self::Literal),
        }
    }

    fn regex_ranges<'a>(&'a self, text: &'a str) -> Box<dyn Iterator<Item = Range<usize>> + 'a> {
        match self {
            Self::Plain(r) => Box::new(
                r.find_iter(text)
                    .map(|m| m.range())
                    .filter(|r| !r.is_empty()),
            ),
            Self::Fancy(r) => Box::new(
                r.find_iter(text)
                    .map_while(Result::ok)
                    .map(|m| m.range())
                    .filter(|r| !r.is_empty()),
            ),
            _ => Box::new(std::iter::empty()),
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    rule: CustomRule,
    pattern: Arc<RulePattern>,
}
impl Entry {
    /// 不截断后伪装全文匹配。已发布规则和敏感保护按原收录大小上限处理。
    fn within_budget(&self, text: &str) -> bool {
        self.rule.mode != MatchMode::Regex
            || self.rule.action == RuleAction::Sensitive
            || text.len() <= REGEX_INPUT_LIMIT
    }
    fn matches(&self, text: &str) -> bool {
        if !self.within_budget(text) {
            return false;
        }
        let p = self.rule.pattern.as_str();
        match self.pattern.as_ref() {
            RulePattern::Detector(d) => d.matches(text, &self.rule),
            RulePattern::Literal => match self.rule.mode {
                MatchMode::Exact => text == p,
                MatchMode::Prefix => text.starts_with(p),
                MatchMode::Suffix => text.ends_with(p),
                MatchMode::Contains => text.contains(p),
                _ => false,
            },
            regex => regex.regex_match(text).unwrap_or(false),
        }
    }
    fn ranges<'a>(&'a self, text: &'a str) -> Box<dyn Iterator<Item = Range<usize>> + 'a> {
        if !self.within_budget(text) {
            return Box::new(std::iter::empty());
        }
        let p = self.rule.pattern.as_str();
        match self.rule.mode {
            MatchMode::Regex | MatchMode::LegacyRegex => self.pattern.regex_ranges(text),
            MatchMode::Contains => Box::new(text.match_indices(p).map(|(i, s)| i..i + s.len())),
            _ => Box::new(
                self.matches(text)
                    .then(|| match self.rule.mode {
                        MatchMode::Prefix => 0..p.len(),
                        MatchMode::Suffix => text.len() - p.len()..text.len(),
                        _ => 0..text.len(),
                    })
                    .into_iter(),
            ),
        }
    }
}

/// 校验单条编辑，包括用户刚填写且尚未启用的表达式。
pub fn validate_rules(rules: &[CustomRule]) -> Result<(), RuleError> {
    check_ids(rules)?;
    for rule in rules {
        RulePattern::build(rule)?;
    }
    Ok(())
}
fn check_ids(rules: &[CustomRule]) -> Result<(), RuleError> {
    if rules.iter().filter(|r| r.builtin.is_none()).count() > MAX_CUSTOM_RULES {
        return Err(RuleError::TooMany);
    }
    let mut ids = HashSet::new();
    for rule in rules {
        rule.check_fields()?;
        if !ids.insert(&rule.id) {
            return Err(RuleError::Identity);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct RuleCache(Arc<OnceLock<CompiledRules>>);
impl PartialEq for RuleCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for RuleCache {}
impl RuleCache {
    pub fn get<'a>(&'a self, rules: &[CustomRule]) -> &'a CompiledRules {
        self.0
            .get_or_init(|| CompiledRules::new(&effective_rules(rules)))
    }
    /// 新版本持有新快照；修改名称、动作、优先级时复用原匹配器。
    pub(crate) fn prepare(
        next: &Clipboard,
        previous: Option<&Clipboard>,
    ) -> Result<Self, RuleError> {
        check_ids(&next.custom_rules)?;
        let old = previous.map(Clipboard::compiled_rules);
        for rule in next.custom_rules.iter().filter(|r| !r.enabled) {
            if previous.is_some_and(|prev| !prev.custom_rules.iter().any(|r| same_pattern(r, rule)))
            {
                RulePattern::build(rule)?;
            }
        }
        let engine = CompiledRules::build(effective_rules(&next.custom_rules), old)?;
        Ok(Self(Arc::new(OnceLock::from(engine))))
    }
}
fn same_pattern(a: &CustomRule, b: &CustomRule) -> bool {
    a.id == b.id && a.mode == b.mode && a.pattern == b.pattern && a.builtin == b.builtin
}

#[derive(Debug, Clone, Default)]
pub struct CompiledRules {
    entries: Arc<[Entry]>,
    exclusion_end: usize,
}
impl CompiledRules {
    pub fn new(rules: &[CustomRule]) -> Self {
        Self::build(rules.to_vec(), None).unwrap_or_default()
    }
    /// 保持稳定排序，禁用项不进入工作集；只关心排除时不需要扫描末尾的收录规则。
    fn build(mut rules: Vec<CustomRule>, old: Option<&Self>) -> Result<Self, RuleError> {
        check_ids(&rules)?;
        rules.retain(|r| r.enabled);
        rules.sort_by_key(CustomRule::order);
        let exclusion_end = rules
            .iter()
            .rposition(|r| r.action == RuleAction::Ignore)
            .map_or(0, |i| i + 1);
        let mut entries = Vec::with_capacity(rules.len());
        for rule in rules {
            let pattern = match old
                .and_then(|old| old.entries.iter().find(|e| same_pattern(&e.rule, &rule)))
            {
                Some(e) => e.pattern.clone(),
                None => Arc::new(RulePattern::build(&rule)?),
            };
            entries.push(Entry { rule, pattern });
        }
        Ok(Self {
            entries: entries.into(),
            exclusion_end,
        })
    }
    /// 仅收录与排除竞争。片段和敏感标记保持各自独立的语义。
    pub fn decision(&self, text: &str) -> Option<&CustomRule> {
        Self::first_decision(&self.entries, text)
    }
    fn first_decision<'a>(entries: &'a [Entry], text: &str) -> Option<&'a CustomRule> {
        entries
            .iter()
            .find(|e| {
                matches!(e.rule.action, RuleAction::Include | RuleAction::Ignore) && e.matches(text)
            })
            .map(|e| &e.rule)
    }
    /// 入库决策遵循首条命中；保护和快捷信息只在对应动作集合内匹配。
    pub fn matches(&self, action: RuleAction, text: &str) -> bool {
        if action == RuleAction::Ignore {
            // 最后一条排除规则之后的收录规则不可能改变入库结果。默认配置不跑结构识别。
            return self.exclusion_end != 0
                && Self::first_decision(&self.entries[..self.exclusion_end], text)
                    .is_some_and(|rule| rule.action == action);
        }
        if action == RuleAction::Include {
            return self
                .decision(text)
                .is_some_and(|rule| rule.action == action);
        }
        self.entries
            .iter()
            .any(|e| e.rule.action == action && e.matches(text))
    }
    /// 返回原始 UTF-8 字节范围，供脱敏和快捷信息提取共用。
    pub fn spans<'a>(
        &'a self,
        action: RuleAction,
        text: &'a str,
    ) -> impl Iterator<Item = (Range<usize>, &'a str)> + 'a {
        self.entries
            .iter()
            .filter(move |e| e.rule.action == action)
            .flat_map(move |e| {
                e.ranges(text)
                    .map(move |range| (range, e.rule.name.as_str()))
            })
    }
}

/// 纯文本模拟：复用同一份优先级、敏感和大小策略，不访问剪贴板、文件及数据库。
pub fn test_rule(
    clipboard: &Clipboard,
    rule: &CustomRule,
    text: &str,
) -> Result<(bool, Option<CustomRule>, bool), RuleError> {
    if text.len() > detect::STRUCTURED_LIMIT {
        return Err(RuleError::TestLimit);
    }
    let mut next = clipboard.clone();
    if let Some(current) = next.custom_rules.iter_mut().find(|r| r.id == rule.id) {
        *current = rule.clone();
    } else {
        next.custom_rules.push(rule.clone());
    }
    next.rule_cache = RuleCache::prepare(&next, Some(clipboard))?;
    let engine = next.compiled_rules();
    let matched = engine
        .entries
        .iter()
        .any(|e| e.rule.id == rule.id && e.matches(text));
    let hit = engine.decision(text);
    let collect = next.capture.text
        && !text.trim().is_empty()
        && next
            .capture
            .max_text_bytes()
            .is_none_or(|max| text.len() as u64 <= max)
        && !hit.is_some_and(|r| r.action == RuleAction::Ignore)
        && (next.sensitive.collect_secrets
            || !(super::contains_secret(text) || engine.matches(RuleAction::Sensitive, text)));
    Ok((matched, hit.cloned(), collect))
}
/// ASCII 词边界可紧贴中文；身份证模板校验日期格式及 X 末位，不计算加权校验和。
pub const TEMPLATES: [(&str, RuleAction, &str); 5] = [
    (
        "tracking",
        RuleAction::Snippet,
        r"(?-u:\b)(?:SF|YT|JT|JDV?)[0-9]{10,15}(?-u:\b)",
    ),
    (
        "identity",
        RuleAction::Sensitive,
        r"(?-u:\b)[1-9][0-9]{5}(?:(?:19|20)[0-9]{2}(?:(?:0[13578]|1[02])(?:0[1-9]|[12][0-9]|3[01])|(?:0[469]|11)(?:0[1-9]|[12][0-9]|30)|02(?:0[1-9]|1[0-9]|2[0-8]))|(?:19(?:0[48]|[2468][048]|[13579][26])|20(?:00|0[48]|[2468][048]|[13579][26]))0229)[0-9]{3}[0-9Xx](?-u:\b)",
    ),
    (
        "ipv4",
        RuleAction::Snippet,
        r"(?-u:\b)(?:(?:25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])\.){3}(?:25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9]?[0-9])(?-u:\b)",
    ),
    (
        "mac",
        RuleAction::Snippet,
        r"(?-u:\b)(?:[0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}(?-u:\b)|(?-u:\b)(?:[0-9A-Fa-f]{2}-){5}[0-9A-Fa-f]{2}(?-u:\b)",
    ),
    (
        "ticket",
        RuleAction::Snippet,
        r"(?-u:\b)[A-Z]{2,5}-[0-9]{4,8}(?-u:\b)",
    ),
];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn rule(pattern: &str, action: RuleAction) -> CustomRule {
        CustomRule::custom("r".into(), "Example".into(), pattern.into(), action)
    }
    fn legacy(pattern: &str) -> Result<RulePattern, RuleError> {
        compile_pattern(pattern, true)
    }
    impl RulePattern {
        fn is_match(&self, s: &str) -> bool {
            self.regex_match(s).unwrap_or(false)
        }
    }
    #[test]
    fn validation_rejects_bad_patterns_names_ids_and_limits() {
        assert_eq!(legacy("[").unwrap_err(), RuleError::Invalid);
        assert_eq!(legacy("a*").unwrap_err(), RuleError::Empty);
        assert_eq!(legacy(&"a".repeat(501)).unwrap_err(), RuleError::TooLong);
        assert_eq!(legacy("(?:a{1000}){1000}").unwrap_err(), RuleError::Invalid);
        assert!(legacy(&"中".repeat(500)).is_ok());
        let mut value = rule("abc", RuleAction::Snippet);
        value.name = "  ".into();
        assert_eq!(validate_rules(&[value]), Err(RuleError::Name));
        let value = rule("abc", RuleAction::Snippet);
        assert_eq!(
            validate_rules(&[value.clone(), value.clone()]),
            Err(RuleError::Identity)
        );
        assert_eq!(
            validate_rules(&vec![value; MAX_CUSTOM_RULES + 1]),
            Err(RuleError::TooMany)
        );
    }
    fn first<'a>(regex: &RulePattern, text: &'a str) -> Option<&'a str> {
        regex.regex_ranges(text).next().map(|range| &text[range])
    }
    #[test]
    fn advanced_syntax_compiles_and_matches() {
        let keep = legacy(r"(?i)(?:https?://)?\K[^/:?#]+").unwrap();
        assert_eq!(
            first(&keep, "https://www.example.com/path"),
            Some("www.example.com")
        );
        let behind = legacy(r"(?<=单号)[0-9]+").unwrap();
        assert_eq!(first(&behind, "单号123456已发出"), Some("123456"));
        let backref = legacy(r"(\w+) \1").unwrap();
        assert!(backref.regex_match("hello hello").unwrap());
        assert!(!backref.regex_match("hello world").unwrap());
        assert_eq!(legacy(r"(a*)\1").unwrap_err(), RuleError::Empty);
    }
    #[test]
    fn disabled_rules_do_not_execute() {
        let mut value = rule("abc", RuleAction::Ignore);
        value.enabled = false;
        let rules = CompiledRules::new(&[value]);
        assert!(!rules.matches(RuleAction::Ignore, "abc"));
    }
    #[test]
    fn templates_match_ascii_and_chinese_neighbors() {
        let samples = [
            "SF1234567890123",
            "110101199003071234",
            "192.168.1.1",
            "AA:BB:CC:DD:EE:FF",
            "ABC-12345",
        ];
        for ((_, _, pattern), sample) in TEMPLATES.iter().zip(samples) {
            let regex = legacy(pattern).unwrap();
            assert!(matches!(regex, RulePattern::Plain(_)));
            assert_eq!(first(&regex, sample), Some(sample));
            let chinese = format!("单号{sample}已发出");
            assert_eq!(first(&regex, &chinese), Some(sample));
            assert!(!regex.is_match(&format!("A{sample}Z")));
        }
        let tracking = legacy(TEMPLATES[0].2).unwrap();
        for prefix in ["SF", "YT", "JT", "JD", "JDV"] {
            assert!(tracking.is_match(&format!("单号{prefix}1234567890123已发出")));
        }
        let identity = legacy(TEMPLATES[1].2).unwrap();
        assert!(identity.is_match("身份证110101199003071234号"));
        assert!(identity.is_match("身份证11010120000229123X号"));
        for bad in [
            "110101199002291234",
            "110101199013071234",
            "110101199004311234",
            "110101190002291234",
        ] {
            assert!(!identity.is_match(bad), "{bad}");
        }
        assert!(!legacy(TEMPLATES[2].2).unwrap().is_match("256.256.256.256"));
        assert!(legacy(TEMPLATES[3].2)
            .unwrap()
            .is_match("地址aa-bb-cc-dd-ee-ff结束"));
    }
    #[test]
    fn revision_snapshots_share_compiled_rules_but_new_revision_rebuilds() {
        let clipboard = crate::settings::Clipboard {
            custom_rules: vec![rule("abc", RuleAction::Ignore)],
            ..Default::default()
        };
        let snapshot = clipboard.clone();
        assert!(std::ptr::eq(
            clipboard.compiled_rules(),
            snapshot.compiled_rules()
        ));
        let json = serde_json::to_value(&clipboard).unwrap();
        assert!(json.get("ruleCache").is_none());
        let next: crate::settings::Clipboard = serde_json::from_value(json).unwrap();
        assert!(!std::ptr::eq(
            clipboard.compiled_rules(),
            next.compiled_rules()
        ));
    }
}
