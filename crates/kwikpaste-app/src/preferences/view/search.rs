//! 偏好搜索只导航到真实设置行，保留搜索前的页面和滚动位置。

use super::*;
use gpui::AnyElement;
use kwikpaste_core::settings::ListStyle;

const HIGHLIGHT_DURATION: Duration = Duration::from_millis(1500);

#[derive(Debug, PartialEq, Eq)]
enum Route {
    Setting,
    Detail,
    Shortcut,
    Panel,
}

struct SearchResult {
    route: Route,
    tab: TabId,
    id: &'static str,
    target: &'static str,
    title: SharedString,
    path: SharedString,
    hint: Option<SharedString>,
}

/// 父项关闭时引导用户手动设置。无间模式下，单独修改密度仍不能调整间距。
fn search_target(
    tab: &schema::Tab,
    setting: &Setting,
    settings: &Settings,
) -> (&'static str, Option<SharedString>) {
    if setting.id == "appearance.headerRow" {
        return (setting.id, None);
    }
    let Some(parent) = setting.parent.filter(|_| setting.is_collapsed(settings)) else {
        return (setting.id, None);
    };
    if setting.id == "appearance.itemGap"
        && settings.clipboard.display.list_style == ListStyle::Seamless
    {
        return (
            "appearance.listStyle",
            Some(i18n::t("preferences:search.noGap")),
        );
    }
    let hint = tab
        .sections
        .iter()
        .flat_map(|section| &section.settings)
        .find(|candidate| candidate.id == parent)
        .map(|candidate| {
            i18n::t_args(
                "preferences:search.parent",
                &[("setting", &text::setting_title(candidate))],
            )
        });
    (parent, hint)
}

/// 组合键的空格和大小写不影响匹配；普通文字仍按完整词组匹配。
fn matches_key(query: &str, key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let normalize = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase()
    };
    normalize(query) == normalize(key)
}

fn rank(
    query: &str,
    title: &str,
    keywords: &[&str],
    extra: impl FnOnce() -> bool,
    description: impl FnOnce() -> SharedString,
) -> Option<u8> {
    if title.eq_ignore_ascii_case(query) {
        Some(0)
    } else if search_matches(query, title, &[]) {
        Some(1)
    } else if search_matches(query, "", keywords) || extra() {
        Some(2)
    } else if search_matches(query, &description(), &[]) {
        Some(3)
    } else {
        None
    }
}

/// 页签名和设置名优先。同一分类只因路径被命中时，保留一个入口，避免整页重复。
fn search_results(tabs: &[schema::Tab], settings: &Settings, query: &str) -> Vec<SearchResult> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    for tab in tabs {
        let name = text::tab_title_of(tab);
        for section in &tab.sections {
            let section_name = text::section_title(section);
            let path = section_heading(&name, section_name.clone(), true, false)
                .unwrap_or_else(|| name.clone());
            let mut path_only = None;
            let mut direct = false;
            for setting in &section.settings {
                let title = text::setting_title(setting);
                let shortcut = shortcut_page::combo_value(settings, setting.id);
                let priority = rank(
                    query,
                    &title,
                    setting.keywords,
                    || {
                        text::options(setting)
                            .iter()
                            .any(|(_, label)| search_matches(query, label, &[]))
                    },
                    || text::setting_description(setting),
                );
                let by_key = matches!(setting.control, Control::ShortcutEntry)
                    && (matches_key(query, shortcut)
                        || matches_key(query, &text::format_shortcut(shortcut)));
                let Some(priority) = (if by_key { Some(0) } else { priority }) else {
                    if path_only.is_none() && search_matches(query, &path, &[]) {
                        path_only = Some(setting);
                    }
                    continue;
                };
                let (target, hint) = search_target(tab, setting, settings);
                let route = if target != setting.id {
                    Route::Setting
                } else {
                    match setting.control {
                        Control::ShortcutEntry => Route::Shortcut,
                        Control::AutoGroupRules
                        | Control::CustomRules
                        | Control::CaptureOrder
                        | Control::RetentionRules => Route::Detail,
                        _ => Route::Setting,
                    }
                };
                direct = true;
                results.push((
                    priority,
                    SearchResult {
                        tab: tab.id,
                        id: setting.id,
                        target,
                        title,
                        path: path.clone(),
                        hint,
                        route,
                    },
                ));
            }
            if let Some(setting) = path_only.filter(|_| !direct) {
                let (target, hint) = search_target(tab, setting, settings);
                let priority = if section_name.eq_ignore_ascii_case(query) {
                    0
                } else {
                    4
                };
                results.push((
                    priority,
                    SearchResult {
                        tab: tab.id,
                        id: setting.id,
                        target,
                        title: section_name,
                        path: name.clone(),
                        hint,
                        route: Route::Setting,
                    },
                ));
            }
        }
    }
    let panel_path = i18n::t("preferences:schema.sections.panelShortcuts.title");
    let shortcuts = text::tab_title(TabId::Shortcuts);
    for (id, title, keys) in shortcut_page::panel_search_entries(settings) {
        let by_key = keys.iter().any(|key| matches_key(query, key));
        let Some(priority) = (if by_key {
            Some(0)
        } else {
            rank(query, &title, &[id], || false, SharedString::default)
        }) else {
            continue;
        };
        let path = if let Some(first) = keys
            .first()
            .filter(|_| id == "pasteNth" && keys.len() == 10)
        {
            format!("{shortcuts} · {panel_path} · {first}…0")
        } else if keys.is_empty() {
            format!("{shortcuts} · {panel_path}")
        } else {
            format!("{shortcuts} · {panel_path} · {}", keys.join(" / "))
        };
        results.push((
            priority,
            SearchResult {
                tab: TabId::Shortcuts,
                id,
                target: id,
                title,
                path: path.into(),
                hint: None,
                route: Route::Panel,
            },
        ));
    }
    for setting in schema::shortcut_settings().into_iter().filter(|setting| {
        matches!(
            setting.id,
            "shortcuts.winV"
                | "shortcuts.doubleTap"
                | "shortcuts.doubleTapSide"
                | "shortcuts.mouseTrigger"
                | "shortcuts.quickPasteModifiers"
                | "shortcuts.switchPrevious"
                | "shortcuts.switchNext"
                | "shortcuts.switchHintPosition"
                | "shortcuts.switchHintSeconds"
        )
    }) {
        let title = text::setting_title(&setting);
        let win_v = setting.id == "shortcuts.winV"
            && (matches_key(query, "Win+V") || matches_key(query, "WinV"));
        let combo = shortcut_page::combo_value(settings, setting.id);
        let by_key = matches_key(query, combo) || matches_key(query, &text::format_shortcut(combo));
        let Some(priority) = (if win_v || by_key {
            Some(0)
        } else {
            rank(
                query,
                &title,
                setting.keywords,
                || false,
                || text::setting_description(&setting),
            )
        }) else {
            continue;
        };
        let target = if setting.id == "shortcuts.quickPasteModifiers" {
            "shortcuts.quickPaste"
        } else if setting.id.starts_with("shortcuts.switch") {
            "shortcuts.quickSwitch"
        } else {
            "shortcuts.openClipboard"
        };
        let parent = i18n::t(&format!("preferences:schema.settings.{target}.title"));
        results.push((
            priority,
            SearchResult {
                tab: TabId::Shortcuts,
                id: setting.id,
                target,
                title,
                path: format!("{shortcuts} · {parent}").into(),
                hint: None,
                route: Route::Shortcut,
            },
        ));
    }
    results.sort_by_key(|(rank, _)| *rank);
    results.into_iter().map(|(_, result)| result).collect()
}

/// 键盘刚移入一行或出现重试操作时，只补齐被裁掉的部分。超高行靠下对齐。
pub(super) fn scroll_row_into_view(
    scroll: &ScrollHandle,
    row: gpui::Bounds<gpui::Pixels>,
    focus: Option<&FocusHandle>,
    window: &mut Window,
) {
    let viewport = scroll.bounds();
    let dy = if row.bottom() > viewport.bottom() {
        viewport.bottom() - row.bottom()
    } else if row.origin.y < viewport.origin.y {
        viewport.origin.y - row.origin.y
    } else {
        return;
    };
    let old = scroll.offset();
    let scroll = scroll.clone();
    let focus = focus.cloned();
    window.on_next_frame(move |window, cx| {
        if scroll.offset() == old && focus.is_none_or(|handle| handle.contains_focused(window, cx))
        {
            scroll.set_offset(gpui::point(old.x, old.y + dy));
            window.refresh();
        }
    });
}

fn selection(index: usize, key: &str, count: usize) -> usize {
    match key {
        "down" => index.saturating_add(1),
        "up" => index.saturating_sub(1),
        _ => index,
    }
    .min(count.saturating_sub(1))
}

impl Preferences {
    fn settings_matches(&self, cx: &App) -> Vec<SearchResult> {
        let portable = core_host::core(cx).is_some_and(|core| core.paths().is_portable());
        search_results(schema::tabs(portable), &self.settings, &self.search_query)
    }

    /// 目标行可以是动态生成的快捷键、同步选项，或主设置列表的一行。
    pub(super) fn target_row(
        &self,
        id: &'static str,
        row: AnyElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        let active = self.highlighted.is_some_and(|(target, _)| target == id);
        let focus = {
            let Ok(mut rows) = self.row_focus.try_borrow_mut() else {
                return row;
            };
            rows.entry(id).or_insert_with(|| RowFocus::new(cx)).clone()
        };
        let handle = focus.handle.clone();
        let scroll = if self.shortcut_detail.is_some() {
            self.shortcut_scroll.clone()
        } else if self.settings_detail.is_some() {
            self.detail_scroll.clone()
        } else {
            self.scroll.clone()
        };
        div()
            .on_children_prepainted(move |bounds, window, cx| {
                let focused = focus.handle.contains_focused(window, cx);
                if focus.inside.replace(focused)
                    || !focused
                    || active
                    || !window.last_input_was_keyboard()
                {
                    return;
                }
                if let Some(bounds) = bounds.first() {
                    scroll_row_into_view(&scroll, *bounds, Some(&focus.handle), window);
                }
            })
            .id(SharedString::from(format!("preferences-row-{id}")))
            .track_focus(&handle)
            .anchor_scroll(self.setting_anchors.get(id).cloned())
            .when(active, |row| {
                row.mx(space(-2.))
                    .px(space(2.))
                    .rounded(theme::radius::MD)
                    .bg(theme::semantic(cx)
                        .accent
                        .subtle
                        .opacity(self.highlight_opacity))
            })
            .child(row)
            .into_any_element()
    }

    /// 定位时立即标出目标，保留原有总时长，仅在最后一小段刷新底色。
    pub(super) fn sample_highlight(&mut self, window: &Window, cx: &App) {
        let Some((_, start)) = self.highlighted else {
            return;
        };
        let remaining = HIGHLIGHT_DURATION.saturating_sub(start.elapsed());
        self.highlight_opacity = 1.;
        if remaining.is_zero() || (cx.reduce_motion() && remaining <= theme::motion::FAST) {
            self.highlighted = None;
        } else if remaining <= theme::motion::FAST {
            let phase = 1. - remaining.as_secs_f32() / theme::motion::FAST.as_secs_f32();
            self.highlight_opacity = 1. - motion::ease_out(phase);
            window.request_animation_frame();
        }
    }

    pub(super) fn reveal_target(
        &mut self,
        id: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_target(id, true, window, cx);
    }

    /// 滚动锚点在下一帧读取新布局，Tab 顺序也要等新页面绘制后才有效。
    /// 取消历史设置预演时复用行定位，但保留编辑前的滚动位置。
    pub(super) fn focus_target(
        &mut self,
        id: &'static str,
        scroll: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let started = Instant::now();
        self.highlighted = Some((id, started));
        let anchor = self
            .setting_anchors
            .entry(id)
            .or_insert_with(|| ScrollAnchor::for_handle(self.scroll.clone()))
            .clone();
        let owner = cx.entity().downgrade();
        window.on_next_frame(move |window, cx| {
            if scroll
                && owner
                    .read_with(cx, |this, _| {
                        this.highlighted == Some((id, started)) && this.search_query.is_empty()
                    })
                    .unwrap_or_default()
            {
                anchor.scroll_to(window, cx);
            }
            window.on_next_frame(move |window, cx| {
                let _ = owner.update(cx, |this, cx| {
                    if this.highlighted != Some((id, started))
                        || !this.search_query.is_empty()
                        || kwikpaste_ui::has_dialog(window, cx)
                        || kwikpaste_ui::menu_open(window)
                    {
                        return;
                    }
                    let Some(row) = this.row_focus.get_mut().get(id) else {
                        window.focus(&this.focus, cx);
                        return;
                    };
                    let row_focus = &row.handle;
                    if let Some(input) = this.number_inputs.get(id) {
                        input.focus(window, cx);
                    } else {
                        window.focus(row_focus, cx);
                        window.focus_next(cx);
                    }
                    // 只读行不把键盘交给相邻的操作，焦点留在设置窗口。
                    if row_focus.is_focused(window) || !row_focus.contains_focused(window, cx) {
                        window.focus(&this.focus, cx);
                    }
                    window.refresh();
                });
            });
        });
        let hold = if cx.reduce_motion() {
            HIGHLIGHT_DURATION
        } else {
            HIGHLIGHT_DURATION.saturating_sub(theme::motion::FAST)
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(hold).await;
            let _ = this.update(cx, |this, cx| {
                if this.highlighted == Some((id, started)) {
                    if cx.reduce_motion() {
                        this.highlighted = None;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// 侧栏收起时只临时展开，重复聚焦可直接覆盖已有内容。
    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.narrow_sidebar_open = false;
        self.search_expanded = self.sidebar_collapsed || Self::narrow_window(window);
        self.search.focus(window, cx);
        self.search.select_all(window, cx);
        cx.notify();
    }

    /// 程序清空输入不会触发 Change，需同步清除查询与独立滚动位置。
    pub(super) fn clear_settings_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_focused(window, cx) || !self.search_query.is_empty() {
            window.focus(&self.focus, cx);
        }
        if !self.search.value(cx).is_empty() {
            self.search.set_value("", window, cx);
        }
        self.search_query = SharedString::default();
        self.search_selected = 0;
        self.search_expanded = false;
        self.search_scroll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    /// 在输入框处理快捷键之前分派搜索操作，录制、弹窗及输入法候选优先。
    pub(super) fn search_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Keystroke { key, modifiers, .. } = &event.keystroke;
        let focus = key.eq_ignore_ascii_case("k")
            && modifiers.secondary()
            && modifiers.number_of_modifiers() == 1;
        let focused = self.search.is_focused(window, cx);
        let escape = key.eq_ignore_ascii_case("escape")
            && !modifiers.modified()
            && (focused || !self.search_query.trim().is_empty());
        let enter = key.eq_ignore_ascii_case("enter") && !modifiers.modified() && focused;
        let arrow = focused
            && !modifiers.modified()
            && !self.search_query.trim().is_empty()
            && matches!(key.as_str(), "up" | "down");
        if !(focus || escape || enter || arrow)
            || self.recording.is_some()
            || self.recording_panel.is_some()
            || self.shortcut_conflict.is_some()
            || kwikpaste_ui::menu_open(window)
            || kwikpaste_ui::has_dialog(window, cx)
            || (focused && self.search.composing(window, cx))
        {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        if focus {
            self.focus_search(window, cx);
        } else if escape {
            self.clear_settings_search(window, cx);
        } else {
            let results = self.settings_matches(cx);
            if results.is_empty() {
                return;
            }
            self.search_selected = selection(self.search_selected, key, results.len());
            if arrow {
                self.search_scroll.scroll_to_item(self.search_selected);
                cx.notify();
            } else if let Some(result) = results.get(self.search_selected) {
                self.open_search_result(result, window, cx);
            }
        }
    }

    /// 导航会移除结果列表，保留父项提示供跳转后查看。
    fn open_search_result(
        &mut self,
        result: &SearchResult,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = result.target;
        match &result.route {
            Route::Setting => self.navigate_to(result.tab, Some(target), window, cx),
            Route::Panel => {
                self.navigate_to(result.tab, Some("shortcuts.panel"), window, cx);
                self.reveal_target(target, window, cx);
            }
            Route::Detail => {
                self.navigate_to(result.tab, Some(target), window, cx);
                self.open_settings_detail(target, window, cx);
            }
            Route::Shortcut => {
                self.navigate_to(result.tab, Some(target), window, cx);
                self.open_shortcut_detail(target, cx);
                self.reveal_shortcut_trigger(result.id, window, cx);
            }
        }
        if let Some(hint) = &result.hint {
            toast::show(Toast::info(hint.clone()), window, cx);
        }
    }

    /// 每个命中项只展示名称、路径与前置条件，编辑仍在原页面完成。
    pub(super) fn render_search_results(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (usize, Vec<AnyElement>) {
        let tokens = theme::semantic(cx);
        let results = self.settings_matches(cx);
        if results.is_empty() {
            return (
                0,
                vec![
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(space(3.))
                        .py(space(12.))
                        .kp_text(TextSize::Sm)
                        .text_color(tokens.text.secondary)
                        .child(PrefIcon::Search.view(rems(1.5), tokens.text.faint))
                        .child(i18n::t("preferences:search.empty"))
                        .into_any_element(),
                ],
            );
        }

        let focused = self.search.is_focused(window, cx);
        let count = results.len();
        let selected = self.search_selected.min(count - 1);
        let rows = results
            .into_iter()
            .enumerate()
            .map(|(index, result)| {
                let first = index == 0;
                let active = focused && selected == index;
                let subtitle = match &result.hint {
                    Some(hint) => i18n::t_args(
                        "preferences:search.group",
                        &[("tab", &result.path), ("section", hint)],
                    ),
                    None => result.path.clone(),
                };
                row_frame(first, tokens)
                    .flex_none()
                    .id(("preferences-result", index))
                    .aria_selected(active)
                    .when(active, |row| row.bg(tokens.accent.subtle))
                    .role(Role::Button)
                    .mx(space(-2.))
                    .px(space(2.))
                    .rounded(theme::radius::MD)
                    .aria_label(format!("{} {subtitle}", result.title))
                    .tab_index(0)
                    .cursor_pointer()
                    .hover(|style| style.bg(tokens.fill.subtle))
                    .focus_visible(|style| style.bg(tokens.fill.strong))
                    .child(row_label(result.title.clone(), subtitle, tokens))
                    .child(PrefIcon::ChevronRight.view(
                        rems(1.),
                        if active {
                            tokens.accent.text
                        } else {
                            tokens.text.faint
                        },
                    ))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_search_result(&result, window, cx)
                    }))
                    .into_any_element()
            })
            .collect();
        (count, rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kwikpaste_core::settings::ListDensity;

    fn find(settings: &Settings, query: &str, id: &str) -> SearchResult {
        search_results(schema::tabs(false), settings, query)
            .into_iter()
            .find(|result| result.id == id)
            .unwrap()
    }

    #[test]
    fn panel_actions_use_the_actual_binding_and_keyboard_selection_opens_the_second_result() {
        let mut settings = Settings::default();
        settings
            .shortcuts
            .panel
            .insert("splitSelected".to_owned(), "secondary-d".to_owned());
        let hits = |query: &str| search_results(schema::tabs(false), &settings, query);
        for query in [
            "拆词",
            &text::format_shortcut("CmdOrCtrl+D").replace('+', " + "),
        ] {
            let results = hits(query);
            assert!(
                results
                    .iter()
                    .any(|r| r.route == Route::Panel && r.id == "splitSelected")
            );
        }
        assert!(
            hits("translateSelected")
                .iter()
                .all(|r| r.id != "translateSelected")
        );
        let paste: Vec<_> = hits("粘贴")
            .into_iter()
            .filter(|result| result.tab == TabId::Shortcuts)
            .collect();
        assert_eq!(paste[0].id, "shortcuts.pastePlain");
        let second = selection(0, "down", paste.len());
        assert_eq!(
            paste[selection(second, "enter", paste.len())].target,
            "shortcuts.quickPaste"
        );
        assert_eq!(selection(second, "up", paste.len()), 0);
        assert_eq!(selection(0, "up", paste.len()), 0);
        assert_eq!(
            selection(paste.len() - 1, "down", paste.len()),
            paste.len() - 1
        );
        assert_eq!(selection(8, "down", 0), 0);
        #[cfg(target_os = "windows")]
        assert_eq!(hits("Win + V")[0].id, "shortcuts.winV");
    }

    #[test]
    fn quick_switch_settings_lead_to_their_own_page() {
        let mut settings = Settings::default();
        settings.shortcuts.switch_next = "Control+F12".to_owned();
        for (query, id) in [
            ("切换到上一条", "shortcuts.switchPrevious"),
            ("Control+F12", "shortcuts.switchNext"),
            ("提示位置", "shortcuts.switchHintPosition"),
        ] {
            let hits = search_results(schema::tabs(false), &settings, query);
            assert_eq!(hits[0].id, id);
            assert_eq!(hits[0].target, "shortcuts.quickSwitch");
            assert!(hits[0].route == Route::Shortcut);
        }
    }

    #[test]
    fn collapsed_results_point_to_the_parent_until_enabled() {
        let mut settings = Settings::default();
        settings.clipboard.feedback.copy_sound = false;
        let volume = find(&settings, "  VoLuMe ", "copy.sound.volume");
        assert_eq!(volume.tab, TabId::Paste);
        assert_eq!(volume.target, "copy.sound");
        assert!(volume.hint.is_some());
        settings.clipboard.feedback.copy_sound = true;
        let enabled = find(&settings, &volume.title, volume.id);
        assert_eq!(enabled.target, enabled.id);
        assert!(enabled.hint.is_none());
    }

    #[test]
    fn gap_requires_both_cards_and_custom_density() {
        let mut settings = Settings::default();
        let gap = |settings: &Settings| find(settings, "12 px", "appearance.itemGap");
        settings.clipboard.display.list_style = ListStyle::Seamless;
        settings.clipboard.display.density = ListDensity::Custom;
        let hidden = gap(&settings);
        assert_eq!(hidden.target, "appearance.listStyle");
        assert_eq!(hidden.hint, Some(i18n::t("preferences:search.noGap")));
        settings.clipboard.display.list_style = ListStyle::Card;
        assert_eq!(gap(&settings).target, "appearance.itemGap");
        settings.clipboard.display.density = ListDensity::Standard;
        assert_eq!(gap(&settings).target, "appearance.listDensity");
    }

    #[test]
    fn search_covers_descriptions_and_categories_and_prioritizes_titles() {
        let settings = Settings::default();
        let image = find(&settings, "20–100", "appearance.imageMaxHeight");
        let category = text::tab_title(TabId::Appearance);
        let hits = search_results(schema::tabs(false), &settings, &category);
        assert!(hits.iter().any(|hit| hit.tab == TabId::Appearance));
        let section = i18n::t("preferences:schema.sections.cards.title");
        let hits = search_results(schema::tabs(false), &settings, &section);
        assert_eq!(
            hits.iter()
                .filter(|hit| hit.tab == TabId::Appearance && hit.title == section)
                .count(),
            1
        );
        let hits = search_results(schema::tabs(false), &settings, &image.title);
        assert_eq!(hits.first().map(|result| result.id), Some(image.id));
        assert!(search_results(schema::tabs(false), &settings, "   ",).is_empty());
        assert!(search_results(schema::tabs(false), &settings, "zzzz",).is_empty());
    }
}
