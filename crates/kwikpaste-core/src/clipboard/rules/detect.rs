//! 只识别文本，不读文件、不联网、不解释或执行命令。结构识别超过预算则跳过，不对截断片段下结论。
use super::{CustomRule, IdOptions};
use crate::clipboard::detect::{EMAIL_RE, URL_RE};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

pub const COMMANDS: &str = "git npm pnpm yarn node npx cargo rustup go python pip docker kubectl curl ssh scp powershell winget brew adb";
pub(super) const STRUCTURED_LIMIT: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Detector {
    Uuid,
    Json,
    Sql,
    Command,
    Stack,
    Log,
    Markdown,
    Code,
    Url,
    Email,
    Ip,
    Domain,
    WindowsPath,
    MacPath,
    DateTime,
    Commit,
    Base64,
    UserId,
    Digits,
    Letters,
    Mixed,
    Snake,
    Camel,
    Kebab,
    Text,
    Branch,
    Port,
    Config,
    Regex,
    RelativePath,
}

/// 数组顺序决定内置默认优先级。键名同时作为配置 ID 的一部分及界面翻译键。
pub const CATALOG: &[(Detector, &str)] = &[
    (Detector::Uuid, "uuid"),
    (Detector::Json, "json"),
    (Detector::Sql, "sql"),
    (Detector::Command, "command"),
    (Detector::Stack, "stack"),
    (Detector::Log, "log"),
    (Detector::Markdown, "markdown"),
    (Detector::Code, "code"),
    (Detector::Url, "url"),
    (Detector::Email, "email"),
    (Detector::Ip, "ip"),
    (Detector::Domain, "domain"),
    (Detector::WindowsPath, "windowsPath"),
    (Detector::MacPath, "macPath"),
    (Detector::DateTime, "dateTime"),
    (Detector::Commit, "commit"),
    (Detector::Base64, "base64"),
    (Detector::UserId, "userId"),
    (Detector::Digits, "digits"),
    (Detector::Camel, "camel"),
    (Detector::Letters, "letters"),
    (Detector::Mixed, "mixed"),
    (Detector::Snake, "snake"),
    (Detector::Kebab, "kebab"),
    (Detector::Text, "text"),
    // 追加，避免挪动已发布规则的默认优先级；Text 的排序键仍然最后。
    (Detector::Branch, "branch"),
    (Detector::Port, "port"),
    (Detector::Config, "config"),
    (Detector::Regex, "regex"),
    (Detector::RelativePath, "relativePath"),
];

impl Detector {
    pub fn key(self) -> &'static str {
        CATALOG
            .iter()
            .find_map(|&(kind, key)| (kind == self).then_some(key))
            .unwrap_or_default()
    }

    /// 固定语法先用首尾字符、长度或分隔符筛掉明显不可能的输入。
    pub(super) fn matches(self, text: &str, rule: &CustomRule) -> bool {
        if text.is_empty() {
            return false;
        }
        if self == Self::Text {
            return !text.trim().is_empty();
        }
        if text.len() > STRUCTURED_LIMIT {
            return false;
        }
        let bytes = text.as_bytes();
        let first = bytes[0];
        match self {
            Self::Uuid => {
                bytes.len() == 36
                    && bytes.iter().enumerate().all(|(i, b)| {
                        if matches!(i, 8 | 13 | 18 | 23) {
                            *b == b'-'
                        } else {
                            b.is_ascii_hexdigit()
                        }
                    })
            }
            Self::UserId => user_id(bytes, &rule.id_options),
            Self::Digits => bytes.iter().all(u8::is_ascii_digit),
            Self::Letters => bytes.iter().all(u8::is_ascii_alphabetic),
            Self::Mixed => {
                bytes.iter().all(u8::is_ascii_alphanumeric)
                    && bytes.iter().any(u8::is_ascii_digit)
                    && bytes.iter().any(u8::is_ascii_alphabetic)
            }
            Self::Snake | Self::Kebab => {
                let sep = if self == Self::Snake { '_' } else { '-' };
                first.is_ascii_alphabetic()
                    && text.contains(sep)
                    && text
                        .split(sep)
                        .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
            }
            Self::Camel => {
                first.is_ascii_alphabetic()
                    && bytes.iter().all(u8::is_ascii_alphanumeric)
                    && bytes
                        .windows(2)
                        .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
            }
            Self::Json => json(text),
            Self::Sql => sql(text),
            Self::Command => text.split_whitespace().next().is_some_and(|name| {
                rule.pattern
                    .split_whitespace()
                    .any(|cmd| cmd.eq_ignore_ascii_case(name))
            }),
            Self::Code => code(text) || json(text) || sql(text),
            Self::Stack => {
                text.contains('\n')
                    && (text.contains("Traceback (most recent call last):")
                        || text.contains("stack backtrace:")
                        || text.lines().any(|l| {
                            l.trim_start().starts_with("at ")
                                && (l.contains(':') || l.contains('('))
                        }))
            }
            Self::Log => {
                text.contains('\n')
                    && text
                        .lines()
                        .filter(|l| {
                            l.split_whitespace().take(5).any(|word| {
                                matches!(
                                    word.trim_matches(['[', ']', ':']),
                                    "TRACE"
                                        | "DEBUG"
                                        | "INFO"
                                        | "WARN"
                                        | "WARNING"
                                        | "ERROR"
                                        | "FATAL"
                                )
                            })
                        })
                        .nth(1)
                        .is_some()
            }
            Self::Markdown => text.lines().any(|line| {
                let s = line.trim_start();
                s.starts_with("```")
                    || s.starts_with("## ")
                    || s.starts_with("# ")
                    || s.starts_with("- [ ] ")
                    || (s.contains("](") && s.contains('[') && s.contains(')'))
                    || s.matches("**").nth(1).is_some()
            }),
            Self::Url => (text.contains('.') || text.contains(':')) && URL_RE.is_match(text),
            Self::Email => text.contains('@') && EMAIL_RE.is_match(text),
            Self::Ip => text.len() <= 45 && text.parse::<IpAddr>().is_ok(),
            Self::Domain => domain(text),
            Self::WindowsPath => {
                (first.is_ascii_alphabetic()
                    && bytes.get(1) == Some(&b':')
                    && matches!(bytes.get(2), Some(b'\\' | b'/'))
                    || text.starts_with(r"\\") && text.len() > 2)
                    && !text.contains(['\n', '\r', '\0'])
            }
            Self::MacPath => {
                (text.starts_with('/') && !text.starts_with("//") || text.starts_with("~/"))
                    && !text.contains(['\n', '\r', '\0'])
            }
            Self::DateTime => first.is_ascii_digit() && text.len() <= 40 && date_time(text),
            Self::Commit => {
                matches!(bytes.len(), 7..=12 | 40 | 64)
                    && bytes.iter().all(u8::is_ascii_hexdigit)
                    && bytes.iter().any(u8::is_ascii_digit)
                    && bytes.iter().any(u8::is_ascii_alphabetic)
            }
            Self::Base64 => base64_candidate(text),
            Self::Port => port(text),
            Self::Branch => branch(text),
            Self::Config => config(text),
            Self::Regex => {
                // 只看组合信号，不编译来自剪贴板的模式。
                !text.contains(['\r', '\n'])
                    && (text.starts_with('^') && text.ends_with('$') || text.starts_with("(?"))
                    && text.contains(['\\', '[', '+', '*', '{', '|'])
            }
            Self::RelativePath => {
                ["./", "../", r".\", r"..\"]
                    .iter()
                    .any(|prefix| text.starts_with(prefix) && text.len() > prefix.len())
                    && !text.contains(['\n', '\r', '\0'])
            }
            Self::Text => false,
        }
    }
}

/// 端口可以单独出现，也可以带冒号或本地解析的主机名；不做 DNS 查询。
fn port(text: &str) -> bool {
    let (host, number) = text.rsplit_once(':').unwrap_or(("", text));
    !number.is_empty()
        && number.len() <= 5
        && number.bytes().all(|b| b.is_ascii_digit())
        && number.parse::<u16>().is_ok_and(|n| n > 0)
        && (host.is_empty()
            || host == "localhost"
            || domain(host)
            || host.parse::<IpAddr>().is_ok()
            || text.parse::<std::net::SocketAddr>().is_ok())
}

/// 识别常用分支前缀，避免把普通斜杠路径一概判为分支。
fn branch(text: &str) -> bool {
    if matches!(text, "main" | "master" | "develop" | "dev") {
        return true;
    }
    let Some((prefix, rest)) = text.split_once('/') else {
        return false;
    };
    matches!(
        prefix,
        "feature"
            | "feat"
            | "fix"
            | "hotfix"
            | "bugfix"
            | "release"
            | "chore"
            | "origin"
            | "refactor"
            | "docs"
            | "test"
    ) && !rest.contains("..")
        && !rest.contains("@{")
        && !rest.ends_with('.')
        && !rest.contains(['~', '^', ':', '?', '*', '[', '\\'])
        && !rest.chars().any(|c| c.is_control() || c.is_whitespace())
        && rest
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
}

/// 常见 .env / INI / TOML / YAML 赋值；两个键值，或一个明确的大写环境变量。
fn config(text: &str) -> bool {
    let mut keys = 0;
    for line in text.lines().take(128).map(str::trim) {
        let Some((key, value)) = line.split_once('=').or_else(|| line.split_once(": ")) else {
            continue;
        };
        let key = key.trim();
        if key.is_empty()
            || value.trim().is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            continue;
        }
        keys += 1;
        if keys >= 2
            || (key.bytes().any(|b| b.is_ascii_uppercase())
                && !key.bytes().any(|b| b.is_ascii_lowercase())
                && line.contains('='))
        {
            return true;
        }
    }
    false
}

/// ID 按 ASCII 字节全文扫描一次；分隔符必须位于两段非空字母数字之间。
fn user_id(bytes: &[u8], options: &IdOptions) -> bool {
    if !(options.min..=options.max).contains(&bytes.len()) {
        return false;
    }
    let (mut letter, mut digit, mut dash, mut separator) = (false, false, false, true);
    for &b in bytes {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' => letter = true,
            b'0'..=b'9' => digit = true,
            b'-' if !separator => dash = true,
            _ => return false,
        }
        separator = b == b'-';
    }
    !separator
        && (!options.letter || letter)
        && (!options.digit || digit)
        && (!options.dash || dash)
}

fn domain(s: &str) -> bool {
    if s.len() > 253 {
        return false;
    }
    let Some((_, tld)) = s.rsplit_once('.') else {
        return false;
    };
    tld.len() >= 2
        && tld.bytes().all(|b| b.is_ascii_alphabetic())
        && s.split('.').all(|part| {
            (1..=63).contains(&part.len())
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn date_time(s: &str) -> bool {
    DateTime::parse_from_rfc3339(s).is_ok()
        || ["%Y-%m-%d", "%Y/%m/%d"]
            .iter()
            .any(|fmt| NaiveDate::parse_from_str(s, fmt).is_ok())
        || NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f").is_ok()
        || ["%H:%M", "%H:%M:%S"]
            .iter()
            .any(|fmt| NaiveTime::parse_from_str(s, fmt).is_ok())
}

/// 只判断候选，不分配解码后的缓冲，也不把短 ID 当成 Base64。
fn base64_candidate(s: &str) -> bool {
    if s.len() < 32 || !s.len().is_multiple_of(4) {
        return false;
    }
    let body = s.trim_end_matches('=');
    s.len() - body.len() <= 2
        && (s.ends_with('=')
            || body.contains(['+', '/'])
            || (body.len() >= 64 && body.bytes().any(|b| b.is_ascii_digit())))
        && body.bytes().any(|b| b.is_ascii_uppercase())
        && body.bytes().any(|b| b.is_ascii_lowercase())
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// 只接受完整、合法的对象或数组，不将 JSON 标量及普通括号文本归为结构化数据。
fn json(text: &str) -> bool {
    let s = text.trim();
    ((s.starts_with('{') && s.ends_with('}')) || (s.starts_with('[') && s.ends_with(']')))
        && serde_json::from_str::<serde_json::Value>(s).is_ok()
}

/// 跳过 SQL 注释后按词检查语句骨架，而不是在普通段落里找一个关键词。
fn sql(mut s: &str) -> bool {
    loop {
        s = s.trim_start();
        if s.starts_with("--") {
            s = s.split_once('\n').map_or("", |(_, rest)| rest);
        } else if s.starts_with("/*") {
            s = s.split_once("*/").map_or("", |(_, rest)| rest);
        } else {
            break;
        }
    }
    if !matches!(
        s.as_bytes().first().map(u8::to_ascii_uppercase),
        Some(b'S' | b'I' | b'U' | b'D' | b'C' | b'A' | b'W')
    ) {
        return false;
    }
    let mut tokens = s
        .split(|c: char| c.is_whitespace() || matches!(c, ';' | '(' | ')' | ','))
        .filter(|v| !v.is_empty());
    let (Some(verb), Some(next)) = (tokens.next(), tokens.next()) else {
        return false;
    };
    if verb.len() > 6 {
        return false;
    }
    let has = |word: &str| tokens.clone().any(|v| word.eq_ignore_ascii_case(v));
    match verb.to_ascii_uppercase().as_str() {
        "SELECT" => {
            has("from")
                || next.parse::<i64>().is_ok()
                || (next.contains(|c: char| c.is_ascii_alphabetic())
                    && s.contains('(')
                    && s.contains(')'))
        }
        "INSERT" => next.eq_ignore_ascii_case("into") && (has("values") || has("select")),
        "UPDATE" => has("set") && s.contains('='),
        "DELETE" => next.eq_ignore_ascii_case("from") && tokens.next().is_some(),
        "CREATE" | "ALTER" | "DROP" => {
            [
                "table",
                "index",
                "view",
                "database",
                "schema",
                "function",
                "trigger",
                "procedure",
            ]
            .iter()
            .any(|k| next.eq_ignore_ascii_case(k))
                && tokens.next().is_some()
        }
        "WITH" => has("as") && has("select") && s.contains('(') && s.contains(')'),
        _ => false,
    }
}

/// 多个语法信号组合；最多取前 128 行作为证据。没有足够证据时不猜语言。
fn code(text: &str) -> bool {
    let s = text.trim();
    if s.starts_with('<')
        && s.ends_with('>')
        && (s.contains("</") || s.ends_with("/>") || s.starts_with("<!DOCTYPE"))
    {
        return true;
    }
    if s.starts_with("#!") && s.contains('/') || s.starts_with("@echo off") && s.contains('\n') {
        return true;
    }
    let closing_brace = s.contains('}');
    let css = closing_brace && s.contains(':') && s.contains(';');
    let mut yaml = 0;
    for line in s.lines().take(128).map(str::trim) {
        let Some(first) = line.split_whitespace().next() else {
            continue;
        };
        let call = line.contains('(') && line.contains(')');
        let braces = closing_brace && line.contains('{');
        let invocation = line.split_once('(').is_some_and(|(name, _)| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'!'))
        });
        if (call
            && (invocation
                && (line.ends_with(';')
                    || line.starts_with("print(")
                    || line.starts_with("console."))
                || braces
                || line.starts_with("def ") && line.ends_with(':')))
            || (line.contains("=>") && (call || braces))
            || (matches!(
                first,
                "let" | "var" | "const" | "int" | "string" | "auto" | "export" | "final"
            ) && line.split_once('=').is_some_and(|(key, value)| {
                key.split_whitespace().count() >= 2 && !value.trim().is_empty()
            }))
            || (matches!(first, "import" | "from" | "use" | "using")
                && (line.contains(" from ") || line.contains(" import ") || line.ends_with(';')))
            || line.starts_with("#include <") && line.ends_with('>')
            || (braces
                && (css
                    || matches!(
                        first,
                        "class" | "interface" | "struct" | "public" | "namespace" | "enum" | "type"
                    )))
            || (line.starts_with('$')
                && line
                    .split_once('=')
                    .is_some_and(|(key, value)| key.trim().len() > 1 && !value.trim().is_empty()))
            || line.starts_with("std::") && line.contains("<<") && line.ends_with(';')
            || line
                .strip_prefix("Get-")
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
            || matches!(first, "echo" | "Write-Host" | "Write-Output")
                && line.split_whitespace().nth(1).is_some()
            || line.strip_prefix("import ").is_some_and(|module| {
                !module.is_empty()
                    && module
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_'))
            })
            || (matches!(first, "printf" | "set" | "dir" | "cd")
                && line.contains(['$', '%', '"', '\'', '=', '\\', '/']))
            || line.starts_with("package ") && s.contains("func ")
        {
            return true;
        }
        if line.split_once(": ").is_some_and(|(key, _)| {
            !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        }) {
            yaml += 1;
            if yaml >= 2 {
                return true;
            }
        }
    }
    false
}
