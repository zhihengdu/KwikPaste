//! 自定义文本规则沿用清理规则的列表与编辑弹框；测试文本只保留在当前弹框。
use super::*;
use kwikpaste_core::clipboard::rules::{
    CaptureResult, CustomRule, Detector, MAX_CUSTOM_RULES, MatchMode, RuleAction, RuleError,
    RuleMatch, TEMPLATES, effective_rules, test_rule, validate_rules,
};
use kwikpaste_ui::{TextArea, TextAreaInput};

fn words(key: &str) -> gpui::SharedString {
    i18n::t(&format!("preferences:customRules.{key}"))
}
fn action_key(action: RuleAction) -> &'static str {
    match action {
        RuleAction::Snippet => "snippet",
        RuleAction::Sensitive => "sensitive",
        RuleAction::Ignore => "ignore",
        RuleAction::Include => "include",
    }
}
fn error_text(error: RuleError) -> &'static str {
    error.message(match i18n::language() {
        i18n::Language::ZhCn => kwikpaste_core::settings::Language::ZhCN,
        i18n::Language::EnUs => kwikpaste_core::settings::Language::EnUS,
    })
}

fn display_name(rule: &CustomRule) -> gpui::SharedString {
    if let Some(kind) = rule.builtin
        && rule.name == kind.key()
    {
        return words(&format!("builtins.{}", kind.key()));
    }
    rule.name.clone().into()
}

/// 表单按 ID 覆盖，避免同优先级规则在编辑时改变顺序。
fn upsert(rules: &mut Vec<CustomRule>, rule: CustomRule) {
    if let Some(current) = rules.iter_mut().find(|r| r.id == rule.id) {
        *current = rule;
    } else {
        rules.push(rule);
    }
}
impl Preferences {
    fn update_custom_rules(&mut self, rules: Vec<CustomRule>, cx: &mut Context<Self>) {
        self.update(
            kwikpaste_core::settings::paths::CUSTOM_RULES,
            json!(rules),
            cx,
        );
    }

    /// 新增、模板和编辑共用表单，只有通过校验后才写设置。
    pub(super) fn open_custom_rule(
        &self,
        existing: Option<CustomRule>,
        template: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rules = &self.settings.clipboard.custom_rules;
        let base = existing.unwrap_or_else(|| {
            let id = (1..=rules.len() + 1)
                .map(|i| format!("text-rule-{i}"))
                .find(|id| !rules.iter().any(|rule| rule.id == *id))
                .unwrap_or_else(|| format!("text-rule-{}", rules.len() + 1));
            let (name, action, pattern) = template
                .and_then(|index| TEMPLATES.get(index))
                .copied()
                .unwrap_or(("new", RuleAction::Include, ""));
            CustomRule::custom(
                id,
                words(&format!("templates.{name}")).to_string(),
                pattern.to_owned(),
                action,
            )
        });
        let editor =
            cx.new(|cx| RuleEditor::new(base, self.settings.clipboard.clone(), window, cx));
        let content = editor.clone();
        let check = editor.clone();
        let answer = form_dialog(
            DialogSpec::new(words("edit"))
                .ok_text(i18n::t("common:actions.save"))
                .cancel_text(i18n::t("common:actions.cancel"))
                .validate(move |_, cx| check.update(cx, |editor, cx| editor.validate(cx))),
            move |_, _| content.clone().into_any_element(),
            window,
            cx,
        );
        let entity = cx.entity().downgrade();
        window
            .spawn(cx, async move |cx| {
                if !answer.await.unwrap_or(false) {
                    return;
                }
                let Ok(Ok(rule)) = cx.update(|_, cx| editor.read(cx).to_rule(cx)) else {
                    return;
                };
                let _ = entity.update(cx, |this, cx| {
                    let mut rules = this.settings.clipboard.custom_rules.clone();
                    upsert(&mut rules, rule);
                    this.update_custom_rules(rules, cx);
                });
            })
            .detach();
    }

    pub(super) fn render_custom_rules(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tokens = theme::semantic(cx);
        let entity = cx.entity().downgrade();
        let rules = effective_rules(&self.settings.clipboard.custom_rules);
        let full = rules.iter().filter(|r| r.builtin.is_none()).count() >= MAX_CUSTOM_RULES;
        let rows = rules.iter().enumerate().map(|(index, rule)| {
            let toggle = entity.clone();
            let edit = entity.clone();
            let remove = entity.clone();
            let toggle_rule = rule.clone();
            let delete_id = rule.id.clone();
            let base = rule.clone();
            div()
                .flex()
                .items_center()
                .gap(space(2.))
                .px(space(3.))
                .py(space(2.))
                .when(index > 0, |row| {
                    row.border_t_1().border_color(tokens.border.divider)
                })
                .child(
                    Switch::new(format!("custom-enabled-{index}"))
                        .small()
                        .checked(rule.enabled)
                        .accessibility_label(display_name(rule))
                        .on_change(move |enabled, _, cx| {
                            if let Some(entity) = toggle.upgrade() {
                                entity.update(cx, |this, cx| {
                                    let mut rules = this.settings.clipboard.custom_rules.clone();
                                    let mut rule = toggle_rule.clone();
                                    rule.enabled = enabled;
                                    upsert(&mut rules, rule);
                                    this.update_custom_rules(rules, cx);
                                });
                            }
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .kp_text(TextSize::Sm)
                                .truncate()
                                .child(display_name(rule)),
                        )
                        .child(
                            div()
                                .kp_text(TextSize::Xs)
                                .text_color(tokens.text.secondary)
                                .truncate()
                                .child(format!(
                                    "{} · {} · {} · {}",
                                    rule.priority,
                                    words(if rule.builtin.is_some() {
                                        "builtin"
                                    } else {
                                        "custom"
                                    }),
                                    words(&format!("actions.{}", action_key(rule.action))),
                                    if rule.description.is_empty() {
                                        words(&format!("modes.{}", mode_key(rule.mode))).to_string()
                                    } else {
                                        rule.description.clone()
                                    }
                                )),
                        ),
                )
                .child(
                    Button::new(format!("custom-edit-{index}"), words("edit"))
                        .small()
                        .ghost()
                        .on_click(move |_, window, cx| {
                            if let Some(entity) = edit.upgrade() {
                                entity.update(cx, |this, cx| {
                                    this.open_custom_rule(Some(base.clone()), None, window, cx)
                                });
                            }
                        }),
                )
                .child(
                    Button::new(
                        format!("custom-delete-{index}"),
                        words(if rule.builtin.is_some() {
                            "reset"
                        } else {
                            "delete"
                        }),
                    )
                    .small()
                    .when(rule.builtin.is_none(), |b| b.danger_outline())
                    .when(rule.builtin.is_some(), |b| b.ghost())
                    .on_click(move |_, _, cx| {
                        if let Some(entity) = remove.upgrade() {
                            entity.update(cx, |this, cx| {
                                let rules = this
                                    .settings
                                    .clipboard
                                    .custom_rules
                                    .iter()
                                    .filter(|rule| rule.id != delete_id)
                                    .cloned()
                                    .collect();
                                this.update_custom_rules(rules, cx);
                            });
                        }
                    }),
                )
        });
        let add = entity.clone();
        let cleanup = entity.clone();
        let template_buttons = TEMPLATES.iter().enumerate().map(|(index, (key, _, _))| {
            let entity = entity.clone();
            Button::new(
                format!("custom-template-{index}"),
                words(&format!("templates.{key}")),
            )
            .small()
            .disabled(full)
            .on_click(move |_, window, cx| {
                if let Some(entity) = entity.upgrade() {
                    entity.update(cx, |this, cx| {
                        this.open_custom_rule(None, Some(index), window, cx)
                    });
                }
            })
        });
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(space(2.))
            .child(
                div()
                    .kp_text(TextSize::Xs)
                    .text_color(tokens.text.secondary)
                    .child(words("order")),
            )
            .child(
                div()
                    .flex()
                    .gap(space(2.))
                    .child(
                        Button::new("custom-add", words("add"))
                            .small()
                            .with_icon(IconName::Plus)
                            .disabled(full)
                            .on_click(move |_, window, cx| {
                                if let Some(entity) = add.upgrade() {
                                    entity.update(cx, |this, cx| {
                                        this.open_custom_rule(None, None, window, cx)
                                    });
                                }
                            }),
                    )
                    .child(
                        Button::new("capture-cleanup", words("cleanup"))
                            .small()
                            .ghost()
                            .on_click(move |_, window, cx| {
                                let _ = cleanup.update(cx, |this, cx| {
                                    this.navigate_to(TabId::Data, None, window, cx);
                                    this.open_settings_detail("history.rules", window, cx);
                                });
                            }),
                    ),
            )
            // 模板是和「添加规则」同款的小按钮，前面一句灰字说明它们是做什么的。
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(space(2.))
                    .pt(space(1.))
                    .child(
                        div()
                            .kp_text(TextSize::Xs)
                            .text_color(tokens.text.secondary)
                            .child(words("fromTemplate")),
                    )
                    .children(template_buttons),
            )
            .child(list_tile(tokens).children(rows))
            .into_any_element()
    }
}

fn mode_key(mode: MatchMode) -> &'static str {
    match mode {
        MatchMode::Exact => "exact",
        MatchMode::Contains => "contains",
        MatchMode::Prefix => "prefix",
        MatchMode::Suffix => "suffix",
        MatchMode::Regex => "regex",
        MatchMode::LegacyRegex => "legacy",
        MatchMode::Detect => "detect",
    }
}
const MODES: [MatchMode; 7] = [
    MatchMode::Exact,
    MatchMode::Contains,
    MatchMode::Prefix,
    MatchMode::Suffix,
    MatchMode::Regex,
    MatchMode::Detect,
    MatchMode::LegacyRegex,
];

struct RuleEditor {
    base: CustomRule,
    clipboard: kwikpaste_core::settings::Clipboard,
    name: TextInput,
    description: TextInput,
    pattern: TextInput,
    priority: TextInput,
    min: TextInput,
    max: TextInput,
    mode: SelectState,
    action: SelectState,
    test: TextAreaInput,
    result: Option<Result<String, RuleError>>,
    testing: Option<gpui::Task<()>>,
    _subscriptions: Vec<Subscription>,
}
impl RuleEditor {
    fn new(
        base: CustomRule,
        clipboard: kwikpaste_core::settings::Clipboard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut field = |key: &str, value: String| {
            let input = TextInput::new(words(key), window, cx);
            input.set_value(value, window, cx);
            input
        };
        let name = field("name", display_name(&base).to_string());
        let description = field("description", base.description.clone());
        let pattern = field("pattern", base.pattern.clone());
        let priority = field("priority", base.priority.to_string());
        let min = field("min", base.id_options.min.to_string());
        let max = field("max", base.id_options.max.to_string());
        let mode = SelectState::new(
            MODES
                .into_iter()
                .filter(|m| match m {
                    MatchMode::Detect => base.builtin.is_some(),
                    MatchMode::LegacyRegex => base.mode == MatchMode::LegacyRegex,
                    _ => true,
                })
                .map(|m| SelectOption::new(mode_key(m), words(&format!("modes.{}", mode_key(m)))))
                .collect(),
            Some(mode_key(base.mode)),
            window,
            cx,
        );
        let action = SelectState::new(
            [
                RuleAction::Include,
                RuleAction::Ignore,
                RuleAction::Snippet,
                RuleAction::Sensitive,
            ]
            .into_iter()
            .map(|a| SelectOption::new(action_key(a), words(&format!("actions.{}", action_key(a)))))
            .collect(),
            Some(action_key(base.action)),
            window,
            cx,
        );
        let test = TextAreaInput::new(words("test"), 2, 4, window, cx);
        let mut subscriptions = vec![
            test.on_change(cx, |this: &mut Self, _, cx| this.clear(cx)),
            mode.on_change(cx, |this: &mut Self, _, cx| this.clear(cx)),
            action.on_change(cx, |this: &mut Self, _, cx| this.clear(cx)),
        ];
        for input in [&name, &description, &pattern, &priority, &min, &max] {
            subscriptions.push(input.on_change(cx, |this: &mut Self, _, cx| this.clear(cx)));
        }
        Self {
            base,
            clipboard,
            name,
            description,
            pattern,
            priority,
            min,
            max,
            mode,
            action,
            test,
            result: None,
            testing: None,
            _subscriptions: subscriptions,
        }
    }
    fn clear(&mut self, cx: &mut Context<Self>) {
        self.testing = None;
        self.result = None;
        cx.notify();
    }
    fn mode(&self, cx: &App) -> MatchMode {
        let selected = self.mode.selected_value(cx);
        MODES
            .into_iter()
            .find(|m| Some(mode_key(*m)) == selected.as_deref())
            .unwrap_or(self.base.mode)
    }
    /// 测试和保存从相同的输入快照生成候选，不在 render 里编译正则。
    fn to_rule(&self, cx: &App) -> Result<CustomRule, RuleError> {
        let mut rule = self.base.clone();
        let name = self.name.value(cx);
        if name != display_name(&rule) {
            rule.name = name.trim().to_owned();
        }
        rule.description = self.description.value(cx).trim().to_owned();
        rule.priority = self
            .priority
            .value(cx)
            .trim()
            .parse()
            .map_err(|_| RuleError::Priority)?;
        rule.mode = self.mode(cx);
        rule.pattern = if rule.mode == MatchMode::Detect && rule.builtin != Some(Detector::Command)
        {
            rule.builtin.map_or("", Detector::key).to_owned()
        } else {
            self.pattern.value(cx).to_string()
        };
        if rule.mode == MatchMode::LegacyRegex && rule.pattern != self.base.pattern {
            rule.mode = MatchMode::Regex;
        }
        if rule.mode == MatchMode::Detect && rule.builtin == Some(Detector::UserId) {
            rule.id_options.min = self
                .min
                .value(cx)
                .trim()
                .parse()
                .map_err(|_| RuleError::Length)?;
            rule.id_options.max = self
                .max
                .value(cx)
                .trim()
                .parse()
                .map_err(|_| RuleError::Length)?;
        }
        rule.action = match self.action.selected_value(cx).as_deref() {
            Some("sensitive") => RuleAction::Sensitive,
            Some("ignore") => RuleAction::Ignore,
            Some("include") => RuleAction::Include,
            _ => RuleAction::Snippet,
        };
        Ok(rule)
    }
    fn validate(&mut self, cx: &mut Context<Self>) -> bool {
        if let Err(err) = self.to_rule(cx).and_then(|r| validate_rules(&[r])) {
            self.result = Some(Err(err));
            cx.notify();
            return false;
        }
        true
    }
    /// 仅显式测试时运行完整优先级链。编辑中的文本不写入设置或历史。
    fn run_test(&mut self, cx: &mut Context<Self>) {
        let rule = match self.to_rule(cx) {
            Ok(rule) => rule,
            Err(error) => {
                self.result = Some(Err(error));
                cx.notify();
                return;
            }
        };
        let clipboard = self.clipboard.clone();
        let text = self.test.value(cx);
        let task = cx
            .background_executor()
            .spawn(async move { test_rule(&clipboard, &rule, &text) });
        // 编辑时丢弃等待任务，旧测试的结果不会覆盖新输入。
        self.testing = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.result = Some(result.map(|tested| {
                    let name = tested
                        .decision
                        .as_ref()
                        .map(display_name)
                        .unwrap_or_else(|| words("default"));
                    let status = match tested.status {
                        RuleMatch::Hit => "hit",
                        RuleMatch::Miss => "miss",
                        RuleMatch::Disabled => "disabled",
                        RuleMatch::OverBudget => "budget",
                        RuleMatch::ExecutionFailed => "failed",
                    };
                    let result = match tested.result {
                        CaptureResult::Include => "actions.include",
                        CaptureResult::Ignore => "actions.ignore",
                        CaptureResult::Protect => "protect",
                        CaptureResult::Sensitive => "storeSensitive",
                        CaptureResult::SecretBlocked => "blockSensitive",
                        CaptureResult::TooLarge => "tooLarge",
                        CaptureResult::NoText => "noText",
                    };
                    format!(
                        "{} · {}: {} · {}",
                        words(status),
                        words("winner"),
                        name,
                        words(result)
                    )
                }));
                this.testing = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}
impl Render for RuleEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = theme::semantic(cx);
        let detector = self.mode(cx) == MatchMode::Detect;
        let field = |label: &str, input: &TextInput| {
            form_field(words(label), Input::new(input).into_any_element(), tokens)
                .flex_1()
                .min_w_0()
        };
        let row = || div().flex().gap(space(2.)).items_center();
        let flag = |key: &'static str, checked: bool, update: fn(&mut CustomRule, bool)| {
            let entity = cx.entity().downgrade();
            Checkbox::new(key)
                .label(words(key))
                .checked(checked)
                .on_change(move |value, _, cx| {
                    let _ = entity.update(cx, |this, cx| {
                        update(&mut this.base, value);
                        this.clear(cx);
                    });
                })
        };
        div()
            .flex()
            .flex_col()
            .gap(space(2.))
            .child(
                row()
                    .child(field("name", &self.name))
                    .child(field("priority", &self.priority))
                    .child(flag("enabled", self.base.enabled, |r, v| r.enabled = v)),
            )
            .child(row().child(field("description", &self.description)))
            .child(
                row()
                    .child(
                        form_field(
                            words("mode"),
                            Select::new(&self.mode).into_any_element(),
                            tokens,
                        )
                        .flex_1()
                        .min_w_0(),
                    )
                    .child(
                        form_field(
                            words("action"),
                            Select::new(&self.action).into_any_element(),
                            tokens,
                        )
                        .flex_1()
                        .min_w_0(),
                    ),
            )
            .when(
                !detector || self.base.builtin == Some(Detector::Command),
                |view| {
                    view.child(row().child(field(
                        if detector { "commands" } else { "pattern" },
                        &self.pattern,
                    )))
                },
            )
            .when(
                detector && self.base.builtin == Some(Detector::UserId),
                |view| {
                    let opt = self.base.id_options;
                    view.child(
                        row()
                            .child(field("min", &self.min))
                            .child(field("max", &self.max)),
                    )
                    .child(
                        row()
                            .flex_wrap()
                            .child(flag("digit", opt.digit, |r, v| r.id_options.digit = v))
                            .child(flag("letter", opt.letter, |r, v| r.id_options.letter = v))
                            .child(flag("dash", opt.dash, |r, v| r.id_options.dash = v)),
                    )
                },
            )
            .child(form_field(
                words("test"),
                TextArea::new(&self.test)
                    .accessibility_label(words("test"))
                    .into_any_element(),
                tokens,
            ))
            .child(
                row()
                    .child(
                        Button::new("rule-test", words("run"))
                            .small()
                            .disabled(self.testing.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.run_test(cx))),
                    )
                    .when_some(self.result.as_ref(), |row, result| {
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .kp_text(TextSize::Xs)
                                .text_color(if result.is_err() {
                                    tokens.status.danger.solid
                                } else {
                                    tokens.text.secondary
                                })
                                .child(match result {
                                    Ok(s) => s.clone(),
                                    Err(e) => error_text(*e).to_owned(),
                                }),
                        )
                    }),
            )
    }
}
