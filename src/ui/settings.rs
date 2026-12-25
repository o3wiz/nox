use super::{
    Execute, StatusTone, apply_settings_update, apply_text_input_command,
    components::{
        ButtonTone, CONTROL_HEIGHT, TOOLTIP_DELAY, Tooltip, WindowsWindowControls,
        color_swatch_badge, icon_button, segmented_button, should_show_windows_window_controls,
        toggle_switch,
    },
    icons::Icon,
    keybindings, on_settings_window_closed, open_or_focus_about_window,
    scrollbar::{
        DEFAULT_SCROLLBAR_WIDTH, ScrollAxis, ScrollbarSource, ScrollbarTrackState,
        resolve_track_press, scroll_offset_for_drag, set_scroll_handle_axis_offset,
        vertical_scrollbar_rail,
    },
    theme::{ICON_SM, ICON_XS, Theme, format_shortcut},
};
use gpui::{prelude::*, *};
use gpui_ce_elements::editable_text::{
    EditableTextElement, EditableTextState, StringStorage, TextChanged,
    actions::{self as input_actions, DEFAULT_INPUT_CONTEXT},
    text_input,
};
use nox::{
    config::{
        self, Binding, Command, Config, ConfigSection, HighlightRule, KeyContext,
        MAX_FILTER_RESIZE_SENSITIVITY, MIN_FILTER_RESIZE_SENSITIVITY, Preset, PresetToggle,
        SearchMode,
    },
    snippet::ParsedSnippet,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

const SIDEBAR_EXPANDED_WIDTH: f32 = 196.0;
const SIDEBAR_COLLAPSED_WIDTH: f32 = 48.0;
const SAVE_DEBOUNCE: Duration = Duration::from_millis(250);
const HIGHLIGHT_COLOR_COL_WIDTH: Pixels = px(40.0);
const ROW_ACTIONS_COL_WIDTH: Pixels = px(82.0);
const COLOR_HEX_INPUT_WIDTH: Pixels = px(88.0);
pub(super) const PRESET_SELECT_TEXT_WIDTH: Pixels = px(176.0);
pub(super) const PRESET_SELECT_TEXT_PLACEHOLDER: &str = "Select text";

const COLOR_PALETTE: &[(&str, &str)] = &[
    ("Rose", "#F38BA8"),
    ("Amber", "#F9D58B"),
    ("Gold", "#E0AF4B"),
    ("Peach", "#FAB387"),
    ("Mint", "#A6E3A1"),
    ("Teal", "#5EEAD4"),
    ("Sky", "#38BDF8"),
    ("Blue", "#89B4FA"),
    ("Lavender", "#CBA6F7"),
    ("Pink", "#F5C2E7"),
    ("Slate", "#8B9BB4"),
    ("Snow", "#E2E8F0"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum AppearanceColorField {
    Background,
    Panel,
    Foreground,
    Muted,
    Accent,
    Border,
    Selection,
    TextSelectionColor,
    MatchForeground,
    MatchBackground,
}

impl AppearanceColorField {
    const ALL: &'static [AppearanceColorField] = &[
        Self::Background,
        Self::Panel,
        Self::Foreground,
        Self::Muted,
        Self::Accent,
        Self::Border,
        Self::Selection,
        Self::TextSelectionColor,
        Self::MatchForeground,
        Self::MatchBackground,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Panel => "panel",
            Self::Foreground => "foreground",
            Self::Muted => "muted",
            Self::Accent => "accent",
            Self::Border => "border",
            Self::Selection => "selection",
            Self::TextSelectionColor => "text-selection-color",
            Self::MatchForeground => "match-foreground",
            Self::MatchBackground => "match-background",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Background => "Background",
            Self::Panel => "Panel surface",
            Self::Foreground => "Primary text",
            Self::Muted => "Muted text",
            Self::Accent => "Accent",
            Self::Border => "Border",
            Self::Selection => "Line selection",
            Self::TextSelectionColor => "Text selection",
            Self::MatchForeground => "Match text",
            Self::MatchBackground => "Match highlight",
        }
    }

    fn get(self, config: &Config) -> &str {
        let a = &config.appearance;
        match self {
            Self::Background => &a.background,
            Self::Panel => &a.panel,
            Self::Foreground => &a.foreground,
            Self::Muted => &a.muted,
            Self::Accent => &a.accent,
            Self::Border => &a.border,
            Self::Selection => &a.selection,
            Self::TextSelectionColor => &a.text_selection_color,
            Self::MatchForeground => &a.match_foreground,
            Self::MatchBackground => &a.match_background,
        }
    }

    fn set(self, config: &mut Config, value: String) {
        let a = &mut config.appearance;
        match self {
            Self::Background => a.background = value,
            Self::Panel => a.panel = value,
            Self::Foreground => a.foreground = value,
            Self::Muted => a.muted = value,
            Self::Accent => a.accent = value,
            Self::Border => a.border = value,
            Self::Selection => a.selection = value,
            Self::TextSelectionColor => a.text_selection_color = value,
            Self::MatchForeground => a.match_foreground = value,
            Self::MatchBackground => a.match_background = value,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FieldKey {
    HighlightName(usize),
    HighlightPattern(usize),
    HighlightColor(usize),
    UiFontFamily,
    UiFontSize,
    FontFamily,
    FontSize,
    ColorToken(AppearanceColorField),
    TextSelectionOpacity,
    OverviewWidth,
    LineHeight,
    TabWidth,
    MaxDisplayChars,
    PollIntervalMs,
    CursorSurroundingLines,
    ContextLines,
    MaxResults,
    SearchHistoryLimit,
    PresetName(usize),
    PresetExpr(usize),
    PresetSelectText(usize),
    WindowTitle,
    WindowWidth,
    WindowHeight,
    ResultsHeight,
    FilterResizeSensitivity,
    RecentLimit,
    StateFile,
    FavoritePath(usize),
    StartupPath(usize),
    BindingKeys(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorPickerTarget {
    Highlight(usize),
    Appearance(AppearanceColorField),
}

impl ColorPickerTarget {
    fn field_key(self) -> FieldKey {
        match self {
            Self::Highlight(index) => FieldKey::HighlightColor(index),
            Self::Appearance(token) => FieldKey::ColorToken(token),
        }
    }

    fn hex_input_id(self) -> ElementId {
        match self {
            Self::Highlight(index) => ("hl-hex", index).into(),
            Self::Appearance(token) => format!("color-hex-{}", token.id()).into(),
        }
    }

    fn hex_input_selector(self) -> String {
        match self {
            Self::Highlight(index) => format!("settings-hl-hex-{index}"),
            Self::Appearance(token) => format!("settings-color-hex-{}", token.id()),
        }
    }

    fn current_color(self, config: &Config) -> Option<&str> {
        match self {
            Self::Highlight(index) => config
                .highlighting
                .rules
                .get(index)
                .map(|rule| rule.color.as_str()),
            Self::Appearance(token) => Some(token.get(config)),
        }
    }
}

struct FieldSlot {
    state: Entity<EditableTextState>,
    last_version: u16,
    _subscriptions: Vec<Subscription>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NewBindingDropdown {
    Action,
    Context,
}

impl NewBindingDropdown {
    fn trigger_id(self) -> &'static str {
        match self {
            Self::Action => "new-kb-action",
            Self::Context => "new-kb-context",
        }
    }

    fn trigger_selector(self) -> &'static str {
        match self {
            Self::Action => "settings-new-kb-action",
            Self::Context => "settings-new-kb-context",
        }
    }

    fn value_selector(self) -> &'static str {
        match self {
            Self::Action => "settings-new-kb-action-value",
            Self::Context => "settings-new-kb-context-value",
        }
    }

    fn menu_id(self) -> &'static str {
        match self {
            Self::Action => "new-kb-action-menu",
            Self::Context => "new-kb-context-menu",
        }
    }

    fn menu_selector(self) -> &'static str {
        match self {
            Self::Action => "settings-new-kb-action-menu",
            Self::Context => "settings-new-kb-context-menu",
        }
    }

    fn list_id(self) -> &'static str {
        match self {
            Self::Action => "new-kb-action-list",
            Self::Context => "new-kb-context-list",
        }
    }

    fn list_selector(self) -> &'static str {
        match self {
            Self::Action => "settings-new-kb-action-list",
            Self::Context => "settings-new-kb-context-list",
        }
    }

    fn option_id_prefix(self) -> &'static str {
        match self {
            Self::Action => "new-kb-action-opt",
            Self::Context => "new-kb-context-opt",
        }
    }

    fn option_selector_prefix(self) -> &'static str {
        match self {
            Self::Action => "settings-new-kb-action-option",
            Self::Context => "settings-new-kb-context-option",
        }
    }

    fn filter_placeholder(self) -> &'static str {
        match self {
            Self::Action => "Filter actions…",
            Self::Context => "Filter contexts…",
        }
    }

    fn empty_label(self) -> &'static str {
        match self {
            Self::Action => "No matching actions",
            Self::Context => "No matching contexts",
        }
    }

    fn min_menu_width(self) -> f32 {
        match self {
            Self::Action => 260.0,
            Self::Context => 220.0,
        }
    }

    fn total_count(self) -> usize {
        match self {
            Self::Action => Command::ALL.len(),
            Self::Context => KeyContext::ALL.len(),
        }
    }

    fn selected_index(self, draft: &NewBindingDraft) -> usize {
        match self {
            Self::Action => draft.action_index % Command::ALL.len(),
            Self::Context => draft.context_index % KeyContext::ALL.len(),
        }
    }

    fn trigger_bounds(self, draft: &NewBindingDraft) -> Rc<Cell<Bounds<Pixels>>> {
        match self {
            Self::Action => draft.action_trigger_bounds.clone(),
            Self::Context => draft.context_trigger_bounds.clone(),
        }
    }

    fn option_text(self, index: usize) -> &'static str {
        match self {
            Self::Action => Command::ALL[index].as_str(),
            Self::Context => KeyContext::ALL[index].as_str(),
        }
    }

    fn filtered_indices(self, query: &str) -> Vec<usize> {
        let q = query.trim().to_ascii_lowercase();
        match self {
            Self::Action => Command::ALL
                .iter()
                .enumerate()
                .filter(|(_, cmd)| q.is_empty() || cmd.as_str().contains(&q))
                .map(|(index, _)| index)
                .collect(),
            Self::Context => KeyContext::ALL
                .iter()
                .enumerate()
                .filter(|(_, ctx)| q.is_empty() || ctx.as_str().to_ascii_lowercase().contains(&q))
                .map(|(index, _)| index)
                .collect(),
        }
    }
}

struct NewBindingDraft {
    action_index: usize,
    context_index: usize,
    keys: Entity<EditableTextState>,
    open_dropdown: Option<NewBindingDropdown>,
    dropdown_filter: Entity<EditableTextState>,
    dropdown_filter_version: u16,
    dropdown_highlighted: usize,
    dropdown_scroll: ScrollHandle,
    action_trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    context_trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    #[default]
    Appearance,
    Viewer,
    Search,
    Patterns,
    Highlighting,
    Window,
    Files,
    Keyboard,
}

impl SettingsSection {
    pub const ALL: &'static [SettingsSection] = &[
        Self::Appearance,
        Self::Viewer,
        Self::Search,
        Self::Patterns,
        Self::Highlighting,
        Self::Window,
        Self::Files,
        Self::Keyboard,
    ];

    pub fn config_section(self) -> ConfigSection {
        match self {
            Self::Appearance => ConfigSection::Appearance,
            Self::Viewer => ConfigSection::Viewer,
            Self::Search | Self::Patterns => ConfigSection::Search,
            Self::Highlighting => ConfigSection::Highlighting,
            Self::Window => ConfigSection::Window,
            Self::Files => ConfigSection::Files,
            Self::Keyboard => ConfigSection::Keyboard,
        }
    }

    pub fn key_name(self) -> &'static str {
        match self {
            Self::Patterns => "patterns",
            _ => self.config_section().key_name(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Viewer => "Viewer",
            Self::Search => "Search",
            Self::Patterns => "Saved Patterns",
            Self::Highlighting => "Highlighting",
            Self::Window => "Window",
            Self::Files => "Files & Session",
            Self::Keyboard => "Keyboard",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Appearance => {
                "Configure interface fonts, log monospace fonts, and semantic color tokens."
            }
            Self::Viewer => {
                "Control gutters, line spacing, overview minimap, selection, following, and file polling."
            }
            Self::Search => "Configure default search options applied to newly opened tabs.",
            Self::Patterns => "Manage saved search patterns and interactive snippet presets.",
            Self::Highlighting => {
                "Colorize matching log lines automatically using ordered regular expressions."
            }
            Self::Window => {
                "Configure window title, default size, filter pane layout, and status bar."
            }
            Self::Files => {
                "Manage session persistence, recent file history, favorite paths, and startup logs."
            }
            Self::Keyboard => {
                "Inspect, search, and customize keyboard shortcuts across all Nox contexts."
            }
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::Palette,
            Self::Viewer => Icon::Sliders,
            Self::Search => Icon::Search,
            Self::Patterns => Icon::ListFilter,
            Self::Highlighting => Icon::Highlighter,
            Self::Window => Icon::AppWindow,
            Self::Files => Icon::Folder,
            Self::Keyboard => Icon::Keyboard,
        }
    }

    pub fn uses_fixed_table_layout(self) -> bool {
        matches!(self, Self::Patterns | Self::Highlighting | Self::Keyboard)
    }
}

pub struct SettingsModal {
    config: Config,
    theme: Theme,
    config_dir: Option<PathBuf>,
    active_section: SettingsSection,
    sidebar_collapsed: bool,
    focus_handle: FocusHandle,
    content_scroll: ScrollHandle,
    table_scroll: ScrollHandle,
    table_vscroll_state: ScrollbarTrackState,
    table_scrollbar_drag: Option<f32>,
    fields: HashMap<FieldKey, FieldSlot>,
    field_errors: HashMap<FieldKey, String>,
    active_color_picker: Option<ColorPickerTarget>,
    keyboard_filter: Entity<EditableTextState>,
    new_binding: Option<NewBindingDraft>,
    pending_persist: HashSet<ConfigSection>,
    persist_task: Option<Task<()>>,
    status_notice: Option<(StatusTone, String)>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsModal {
    pub fn new(
        config: Config,
        config_dir: Option<PathBuf>,
        initial_section: SettingsSection,
        sidebar_collapsed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = Theme::from_config(&config, cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let keyboard_filter = cx.new(|cx| EditableTextState::new(StringStorage::default(), cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &keyboard_filter,
                window,
                |this, _, _: &TextChanged, _, cx| {
                    this.table_scroll.set_offset(point(px(0.), px(0.)));
                    this.table_scrollbar_drag = None;
                    cx.notify();
                },
            ),
            cx.on_focus_lost(window, |this, window, cx| {
                this.focus_handle.focus(window, cx);
            }),
            cx.on_app_quit(|this, cx| {
                let dirty = this.take_pending_persist();
                if !dirty.is_empty() {
                    let _ = apply_settings_update(this.config.clone(), dirty, true, cx);
                }
                async {}
            }),
            cx.on_release(|this, cx| {
                let dirty = this.take_pending_persist();
                if !dirty.is_empty() {
                    let _ = apply_settings_update(this.config.clone(), dirty, true, cx);
                }
                on_settings_window_closed(this.active_section, this.sidebar_collapsed, cx);
            }),
        ];

        let mut this = Self {
            config,
            theme,
            config_dir,
            active_section: initial_section,
            sidebar_collapsed,
            focus_handle,
            content_scroll: ScrollHandle::new(),
            table_scroll: ScrollHandle::new(),
            table_vscroll_state: ScrollbarTrackState::new(),
            table_scrollbar_drag: None,
            fields: HashMap::new(),
            field_errors: HashMap::new(),
            active_color_picker: None,
            keyboard_filter,
            new_binding: None,
            pending_persist: HashSet::new(),
            persist_task: None,
            status_notice: None,
            _subscriptions: subscriptions,
        };
        this.rebuild_section_fields(window, cx);
        this
    }

    #[cfg(test)]
    pub fn active_section(&self) -> SettingsSection {
        self.active_section
    }

    #[cfg(test)]
    pub fn sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }

    #[cfg(test)]
    pub fn table_vscroll_layout(&self) -> Option<super::scrollbar::ScrollbarLayout> {
        self.table_vscroll_state.layout()
    }

    #[cfg(test)]
    pub fn is_table_scrollbar_dragging(&self) -> bool {
        self.table_scrollbar_drag.is_some()
    }

    #[cfg(test)]
    pub fn table_scroll_offset(&self) -> Point<Pixels> {
        self.table_scroll.offset()
    }

    #[cfg(test)]
    pub fn new_binding_selection(&self) -> Option<(Command, KeyContext)> {
        self.new_binding.as_ref().map(|draft| {
            (
                Command::ALL[draft.action_index % Command::ALL.len()],
                KeyContext::ALL[draft.context_index % KeyContext::ALL.len()],
            )
        })
    }

    fn take_pending_persist(&mut self) -> Vec<ConfigSection> {
        self.persist_task = None;
        self.pending_persist.drain().collect()
    }

    pub fn focused_text_input(
        &self,
        window: &Window,
        cx: &App,
    ) -> Option<Entity<EditableTextState>> {
        if self.active_section == SettingsSection::Keyboard
            && self
                .keyboard_filter
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            return Some(self.keyboard_filter.clone());
        }
        if let Some(draft) = &self.new_binding {
            if draft.open_dropdown.is_some()
                && draft
                    .dropdown_filter
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window)
            {
                return Some(draft.dropdown_filter.clone());
            }
            if draft.keys.read(cx).focus_handle(cx).is_focused(window) {
                return Some(draft.keys.clone());
            }
        }
        self.fields
            .values()
            .find(|slot| slot.state.read(cx).focus_handle(cx).is_focused(window))
            .map(|slot| slot.state.clone())
    }

    fn handle_action(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::CloseSettings => self.handle_escape(window, cx),
            Command::OpenAbout => {
                open_or_focus_about_window(self.config.clone(), Some(window), cx);
            }
            Command::OpenSettings | Command::CloseTab => self.close_window(window, cx),
            Command::Quit => {
                self.flush_pending_persist(cx);
                cx.quit();
            }
            Command::MoveToLineStart
            | Command::MoveToLineEnd
            | Command::SelectToLineStart
            | Command::SelectToLineEnd
            | Command::DeleteToLineStart
            | Command::DeleteToLineEnd => {
                if let Some(input) = self.focused_text_input(window, cx) {
                    apply_text_input_command(&input, command, window, cx);
                }
            }
            _ => {}
        }
    }

    fn handle_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_color_picker.is_some() {
            self.close_color_picker(window, cx);
            return;
        }
        if self
            .new_binding
            .as_ref()
            .is_some_and(|draft| draft.open_dropdown.is_some())
        {
            self.close_new_binding_dropdown(window, cx);
            return;
        }
        if self.new_binding.is_some() {
            self.cancel_new_binding(window, cx);
            return;
        }
        self.close_window(window, cx);
    }

    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_pending_persist(cx);
        on_settings_window_closed(self.active_section, self.sidebar_collapsed, cx);
        window.remove_window();
    }

    fn dispatch_update(
        &mut self,
        dirty_sections: Vec<ConfigSection>,
        persist_now: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        match apply_settings_update(self.config.clone(), dirty_sections, persist_now, cx) {
            Ok(()) => {
                if persist_now && self.config_dir.is_some() {
                    self.status_notice = Some((StatusTone::Success, "Saved".to_owned()));
                }
                true
            }
            Err(error) => {
                self.status_notice = Some((StatusTone::Error, format!("Save failed: {error}")));
                false
            }
        }
    }

    pub fn flush_pending_persist(&mut self, cx: &mut Context<Self>) {
        let dirty_sections = self.take_pending_persist();
        if dirty_sections.is_empty() {
            return;
        }
        self.dispatch_update(dirty_sections, true, cx);
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    fn select_section(
        &mut self,
        section: SettingsSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_section == section {
            return;
        }
        self.flush_pending_persist(cx);
        self.active_section = section;
        self.active_color_picker = None;
        self.new_binding = None;
        self.content_scroll.set_offset(point(px(0.), px(0.)));
        self.table_scroll.set_offset(point(px(0.), px(0.)));
        self.table_vscroll_state.clear();
        self.table_scrollbar_drag = None;
        self.rebuild_section_fields(window, cx);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn reset_active_section(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let section = self.active_section;
        let config_section = section.config_section();
        match section {
            SettingsSection::Search => {
                let defaults = Config::defaults().search;
                self.config.search.mode = defaults.mode;
                self.config.search.case_sensitive = defaults.case_sensitive;
                self.config.search.whole_word = defaults.whole_word;
                self.config.search.invert = defaults.invert;
                self.config.search.highlight_matches = defaults.highlight_matches;
                self.config.search.context_lines = defaults.context_lines;
                self.config.search.max_results = defaults.max_results;
                self.config.search.history_limit = defaults.history_limit;
            }
            SettingsSection::Patterns => {
                self.config.search.presets = Config::defaults().search.presets;
            }
            _ => self.config.reset_section(config_section),
        }
        self.active_color_picker = None;
        self.new_binding = None;
        self.table_scroll.set_offset(point(px(0.), px(0.)));
        self.table_vscroll_state.clear();
        self.table_scrollbar_drag = None;
        self.refresh_theme(cx);
        self.rebuild_section_fields(window, cx);
        if self.emit_change(config_section, true, cx) {
            self.status_notice = Some((
                StatusTone::Success,
                format!("Reset {} to defaults", section.label()),
            ));
        }
        cx.notify();
    }

    fn scroll_table_to_bottom(&self) {
        self.table_scroll.scroll_to_bottom();
    }

    fn handle_table_scrollbar_press(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(layout) = self.table_vscroll_state.layout() else {
            return;
        };
        let press = resolve_track_press(layout, ScrollAxis::Vertical, position);
        self.table_scrollbar_drag = Some(press.grab_offset);
        if let Some(offset) = press.jump_to {
            set_scroll_handle_axis_offset(&self.table_scroll, ScrollAxis::Vertical, offset);
        }
        cx.notify();
    }

    fn handle_table_scrollbar_drag_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(grab_offset) = self.table_scrollbar_drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.table_scrollbar_drag = None;
            cx.notify();
            return;
        }
        let Some(layout) = self.table_vscroll_state.layout() else {
            return;
        };
        let offset =
            scroll_offset_for_drag(layout, ScrollAxis::Vertical, event.position, grab_offset);
        set_scroll_handle_axis_offset(&self.table_scroll, ScrollAxis::Vertical, offset);
        cx.notify();
    }

    fn refresh_theme(&mut self, cx: &App) {
        self.theme = Theme::from_config(&self.config, cx);
    }

    fn emit_change(
        &mut self,
        section: ConfigSection,
        persist_now: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if persist_now {
            self.pending_persist.remove(&section);
            if self.pending_persist.is_empty() {
                self.persist_task = None;
            }
            self.dispatch_update(vec![section], true, cx)
        } else {
            self.pending_persist.insert(section);
            let ok = self.dispatch_update(vec![section], false, cx);
            self.persist_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SAVE_DEBOUNCE).await;
                let _ = this.update(cx, |this, cx| {
                    this.flush_pending_persist(cx);
                });
            }));
            ok
        }
    }

    fn insert_field(
        &mut self,
        key: FieldKey,
        initial: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = cx.new(|cx| EditableTextState::new(StringStorage::from(initial), cx));
        let last_version = state.read(cx).version();
        let focus = state.read(cx).focus_handle(cx);
        let sub_change = cx.subscribe_in(&state, window, move |this, _, _: &TextChanged, w, cx| {
            this.on_field_changed(key, w, cx);
        });
        let sub_blur = cx.on_blur(&focus, window, |this, _, cx| {
            this.flush_pending_persist(cx);
        });
        self.fields.insert(
            key,
            FieldSlot {
                state,
                last_version,
                _subscriptions: vec![sub_change, sub_blur],
            },
        );
    }

    fn set_field_silently(&mut self, key: FieldKey, value: &str, cx: &mut Context<Self>) {
        if let Some(slot) = self.fields.get_mut(&key) {
            let version = slot.state.update(cx, |state, cx| {
                if state.as_str() != value {
                    state.emplace(value, cx);
                }
                state.version()
            });
            slot.last_version = version;
        }
        self.field_errors.remove(&key);
    }

    fn rebuild_section_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.clear();
        self.field_errors.clear();
        match self.active_section {
            SettingsSection::Highlighting => {
                let rules = self.config.highlighting.rules.clone();
                for (index, rule) in rules.into_iter().enumerate() {
                    self.insert_field(FieldKey::HighlightName(index), rule.name, window, cx);
                    self.insert_field(FieldKey::HighlightPattern(index), rule.pattern, window, cx);
                    self.insert_field(FieldKey::HighlightColor(index), rule.color, window, cx);
                }
            }
            SettingsSection::Appearance => {
                let a = self.config.appearance.clone();
                self.insert_field(FieldKey::UiFontFamily, a.ui_font_family, window, cx);
                self.insert_field(
                    FieldKey::UiFontSize,
                    format_float(a.ui_font_size),
                    window,
                    cx,
                );
                self.insert_field(FieldKey::FontFamily, a.font_family, window, cx);
                self.insert_field(FieldKey::FontSize, format_float(a.font_size), window, cx);
                self.insert_field(
                    FieldKey::TextSelectionOpacity,
                    format!("{:.2}", a.text_selection_opacity),
                    window,
                    cx,
                );
                for token in AppearanceColorField::ALL {
                    let val = token.get(&self.config).to_owned();
                    self.insert_field(FieldKey::ColorToken(*token), val, window, cx);
                }
            }
            SettingsSection::Viewer => {
                let v = self.config.viewer.clone();
                self.insert_field(
                    FieldKey::OverviewWidth,
                    format_float(v.overview_width),
                    window,
                    cx,
                );
                self.insert_field(
                    FieldKey::LineHeight,
                    format_float(v.line_height),
                    window,
                    cx,
                );
                self.insert_field(FieldKey::TabWidth, v.tab_width.to_string(), window, cx);
                self.insert_field(
                    FieldKey::MaxDisplayChars,
                    v.max_display_chars.to_string(),
                    window,
                    cx,
                );
                self.insert_field(
                    FieldKey::PollIntervalMs,
                    v.poll_interval_ms.to_string(),
                    window,
                    cx,
                );
                self.insert_field(
                    FieldKey::CursorSurroundingLines,
                    v.cursor_surrounding_lines.to_string(),
                    window,
                    cx,
                );
            }
            SettingsSection::Search => {
                let s = self.config.search.clone();
                self.insert_field(
                    FieldKey::ContextLines,
                    s.context_lines.to_string(),
                    window,
                    cx,
                );
                self.insert_field(FieldKey::MaxResults, s.max_results.to_string(), window, cx);
                self.insert_field(
                    FieldKey::SearchHistoryLimit,
                    s.history_limit.to_string(),
                    window,
                    cx,
                );
            }
            SettingsSection::Patterns => {
                let presets = self.config.search.presets.clone();
                for (index, preset) in presets.into_iter().enumerate() {
                    let expr = preset
                        .snippet
                        .clone()
                        .or(preset.pattern.clone())
                        .unwrap_or_default();
                    let select_text = preset.select_text.unwrap_or_default();
                    self.insert_field(FieldKey::PresetName(index), preset.name, window, cx);
                    self.insert_field(FieldKey::PresetExpr(index), expr, window, cx);
                    self.insert_field(FieldKey::PresetSelectText(index), select_text, window, cx);
                }
            }
            SettingsSection::Window => {
                let w = self.config.window.clone();
                self.insert_field(FieldKey::WindowTitle, w.title, window, cx);
                self.insert_field(FieldKey::WindowWidth, format_float(w.width), window, cx);
                self.insert_field(FieldKey::WindowHeight, format_float(w.height), window, cx);
                self.insert_field(
                    FieldKey::ResultsHeight,
                    format_float(w.results_height),
                    window,
                    cx,
                );
                self.insert_field(
                    FieldKey::FilterResizeSensitivity,
                    format!("{:.1}", w.filter_resize_sensitivity),
                    window,
                    cx,
                );
            }
            SettingsSection::Files => {
                let f = self.config.files.clone();
                self.insert_field(
                    FieldKey::RecentLimit,
                    f.recent_limit.to_string(),
                    window,
                    cx,
                );
                self.insert_field(
                    FieldKey::StateFile,
                    f.state_file.unwrap_or_default(),
                    window,
                    cx,
                );
                for (index, path) in f.favorites.into_iter().enumerate() {
                    self.insert_field(FieldKey::FavoritePath(index), path, window, cx);
                }
                for (index, path) in f.startup.into_iter().enumerate() {
                    self.insert_field(FieldKey::StartupPath(index), path, window, cx);
                }
            }
            SettingsSection::Keyboard => {
                let bindings = self.config.keyboard.bindings.clone();
                for (index, binding) in bindings.into_iter().enumerate() {
                    self.insert_field(FieldKey::BindingKeys(index), binding.keys, window, cx);
                }
            }
        }
    }

    fn on_field_changed(&mut self, key: FieldKey, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(slot) = self.fields.get_mut(&key) else {
            return;
        };
        let (version, raw_text) = {
            let state = slot.state.read(cx);
            (state.version(), state.as_str().to_owned())
        };
        if version == slot.last_version {
            return;
        }
        slot.last_version = version;
        let text = raw_text.replace(['\r', '\n'], "");
        if text != raw_text {
            self.set_field_silently(key, &text, cx);
        }

        match self.apply_field_text(key, &text, cx) {
            Ok(Some(section)) => {
                self.field_errors.remove(&key);
                if matches!(section, ConfigSection::Appearance | ConfigSection::Keyboard) {
                    self.refresh_theme(cx);
                }
                self.emit_change(section, false, cx);
            }
            Ok(None) => {
                self.field_errors.remove(&key);
            }
            Err(error) => {
                self.field_errors.insert(key, error);
            }
        }
        cx.notify();
    }

    fn apply_field_text(
        &mut self,
        key: FieldKey,
        text: &str,
        _cx: &App,
    ) -> Result<Option<ConfigSection>, String> {
        let trimmed = text.trim();
        match key {
            FieldKey::HighlightName(index) => {
                let Some(rule) = self.config.highlighting.rules.get_mut(index) else {
                    return Ok(None);
                };
                rule.name = text.to_owned();
                Ok(Some(ConfigSection::Highlighting))
            }
            FieldKey::HighlightPattern(index) => {
                let Some(rule) = self.config.highlighting.rules.get(index) else {
                    return Ok(None);
                };
                regex::RegexBuilder::new(text)
                    .case_insensitive(!rule.case_sensitive)
                    .build()
                    .map_err(|err| format!("Invalid regex: {err}"))?;
                self.config.highlighting.rules[index].pattern = text.to_owned();
                Ok(Some(ConfigSection::Highlighting))
            }
            FieldKey::HighlightColor(index) => {
                if index >= self.config.highlighting.rules.len() {
                    return Ok(None);
                }
                config::color(trimmed).map_err(|_| "Expected #RRGGBB color".to_owned())?;
                self.config.highlighting.rules[index].color = trimmed.to_ascii_uppercase();
                Ok(Some(ConfigSection::Highlighting))
            }
            FieldKey::UiFontFamily => {
                if trimmed.is_empty() {
                    return Err("Font family cannot be empty".to_owned());
                }
                self.config.appearance.ui_font_family = trimmed.to_owned();
                Ok(Some(ConfigSection::Appearance))
            }
            FieldKey::UiFontSize => {
                let val = parse_f32_range(trimmed, 8.0, 32.0, "UI font size")?;
                self.config.appearance.ui_font_size = val;
                Ok(Some(ConfigSection::Appearance))
            }
            FieldKey::FontFamily => {
                if trimmed.is_empty() {
                    return Err("Font family cannot be empty".to_owned());
                }
                self.config.appearance.font_family = trimmed.to_owned();
                Ok(Some(ConfigSection::Appearance))
            }
            FieldKey::FontSize => {
                let val = parse_f32_range(trimmed, 8.0, 32.0, "Mono font size")?;
                self.config.appearance.font_size = val;
                Ok(Some(ConfigSection::Appearance))
            }
            FieldKey::ColorToken(token) => {
                config::color(trimmed).map_err(|_| "Expected #RRGGBB color".to_owned())?;
                token.set(&mut self.config, trimmed.to_ascii_uppercase());
                Ok(Some(ConfigSection::Appearance))
            }
            FieldKey::TextSelectionOpacity => {
                let val = parse_f32_range(trimmed, 0.0, 1.0, "Opacity")?;
                self.config.appearance.text_selection_opacity = val;
                Ok(Some(ConfigSection::Appearance))
            }
            FieldKey::OverviewWidth => {
                let val = parse_f32_range(trimmed, 8.0, 64.0, "Overview width")?;
                self.config.viewer.overview_width = val;
                Ok(Some(ConfigSection::Viewer))
            }
            FieldKey::LineHeight => {
                let val = parse_f32_range(trimmed, 16.0, 64.0, "Line height")?;
                self.config.viewer.line_height = val;
                Ok(Some(ConfigSection::Viewer))
            }
            FieldKey::TabWidth => {
                let val = parse_usize_range(trimmed, 1, 16, "Tab width")?;
                self.config.viewer.tab_width = val;
                Ok(Some(ConfigSection::Viewer))
            }
            FieldKey::MaxDisplayChars => {
                let val = parse_usize_range(trimmed, 256, 1_000_000, "Max display chars")?;
                self.config.viewer.max_display_chars = val;
                Ok(Some(ConfigSection::Viewer))
            }
            FieldKey::PollIntervalMs => {
                let val = parse_u64_range(trimmed, 100, 60_000, "Poll interval")?;
                self.config.viewer.poll_interval_ms = val;
                Ok(Some(ConfigSection::Viewer))
            }
            FieldKey::CursorSurroundingLines => {
                let val = parse_usize_range(trimmed, 0, 1000, "Surrounding lines")?;
                self.config.viewer.cursor_surrounding_lines = val;
                Ok(Some(ConfigSection::Viewer))
            }
            FieldKey::ContextLines => {
                let val = parse_usize_range(trimmed, 0, 100, "Context lines")?;
                self.config.search.context_lines = val;
                Ok(Some(ConfigSection::Search))
            }
            FieldKey::MaxResults => {
                let val = parse_usize_range(trimmed, 1, 10_000_000, "Max results")?;
                self.config.search.max_results = val;
                Ok(Some(ConfigSection::Search))
            }
            FieldKey::SearchHistoryLimit => {
                let val = parse_usize_range(
                    trimmed,
                    0,
                    nox::config::MAX_SEARCH_HISTORY_LIMIT,
                    "Search history limit",
                )?;
                self.config.search.history_limit = val;
                Ok(Some(ConfigSection::Search))
            }
            FieldKey::PresetName(index) => {
                let Some(preset) = self.config.search.presets.get_mut(index) else {
                    return Ok(None);
                };
                preset.name = text.to_owned();
                Ok(Some(ConfigSection::Search))
            }
            FieldKey::PresetExpr(index) => {
                let Some(existing) = self.config.search.presets.get(index).cloned() else {
                    return Ok(None);
                };
                let mut candidate = existing;
                if candidate.is_snippet() {
                    candidate.snippet = Some(text.to_owned());
                    candidate.pattern = None;
                } else {
                    candidate.pattern = Some(text.to_owned());
                    candidate.snippet = None;
                }
                validate_preset(&candidate)?;
                self.config.search.presets[index] = candidate;
                Ok(Some(ConfigSection::Search))
            }
            FieldKey::PresetSelectText(index) => {
                let Some(preset) = self.config.search.presets.get_mut(index) else {
                    return Ok(None);
                };
                if preset.is_snippet() {
                    preset.select_text = None;
                    return Ok(None);
                }
                preset.select_text = if text.is_empty() {
                    None
                } else {
                    Some(text.to_owned())
                };
                Ok(Some(ConfigSection::Search))
            }
            FieldKey::WindowTitle => {
                self.config.window.title = text.to_owned();
                Ok(Some(ConfigSection::Window))
            }
            FieldKey::WindowWidth => {
                let val = parse_f32_range(trimmed, 640.0, 7680.0, "Width")?;
                self.config.window.width = val;
                Ok(Some(ConfigSection::Window))
            }
            FieldKey::WindowHeight => {
                let val = parse_f32_range(trimmed, 480.0, 4320.0, "Height")?;
                self.config.window.height = val;
                Ok(Some(ConfigSection::Window))
            }
            FieldKey::ResultsHeight => {
                let val = parse_f32_range(trimmed, 100.0, 1200.0, "Results height")?;
                self.config.window.results_height = val;
                Ok(Some(ConfigSection::Window))
            }
            FieldKey::FilterResizeSensitivity => {
                let val = parse_f32_range(
                    trimmed,
                    MIN_FILTER_RESIZE_SENSITIVITY,
                    MAX_FILTER_RESIZE_SENSITIVITY,
                    "Sensitivity",
                )?;
                self.config.window.filter_resize_sensitivity = val;
                Ok(Some(ConfigSection::Window))
            }
            FieldKey::RecentLimit => {
                let val = parse_usize_range(trimmed, 0, 1000, "Recent limit")?;
                self.config.files.recent_limit = val;
                Ok(Some(ConfigSection::Files))
            }
            FieldKey::StateFile => {
                self.config.files.state_file = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_owned())
                };
                Ok(Some(ConfigSection::Files))
            }
            FieldKey::FavoritePath(index) => {
                let Some(entry) = self.config.files.favorites.get_mut(index) else {
                    return Ok(None);
                };
                *entry = text.to_owned();
                Ok(Some(ConfigSection::Files))
            }
            FieldKey::StartupPath(index) => {
                let Some(entry) = self.config.files.startup.get_mut(index) else {
                    return Ok(None);
                };
                *entry = text.to_owned();
                Ok(Some(ConfigSection::Files))
            }
            FieldKey::BindingKeys(index) => {
                if index >= self.config.keyboard.bindings.len() {
                    return Ok(None);
                }
                if trimmed.is_empty() {
                    return Err("Key sequence cannot be empty".to_owned());
                }
                let mut candidate = self.config.clone();
                candidate.keyboard.bindings[index].keys = trimmed.to_owned();
                candidate.validate().map_err(|err| err.to_string())?;
                keybindings(&candidate).map_err(|err| format!("Invalid keystroke: {err}"))?;
                self.config.keyboard.bindings[index].keys = trimmed.to_owned();
                Ok(Some(ConfigSection::Keyboard))
            }
        }
    }

    fn reconcile_color_picker_field(&mut self, target: ColorPickerTarget, cx: &mut Context<Self>) {
        if let Some(current) = target.current_color(&self.config).map(str::to_owned) {
            self.set_field_silently(target.field_key(), &current, cx);
        } else {
            self.field_errors.remove(&target.field_key());
        }
    }

    fn close_color_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.active_color_picker.take() {
            self.reconcile_color_picker_field(prev, cx);
            self.flush_pending_persist(cx);
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    fn toggle_color_picker(
        &mut self,
        target: ColorPickerTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_color_picker == Some(target) {
            self.close_color_picker(window, cx);
            return;
        }
        if let Some(prev) = self.active_color_picker.take() {
            self.reconcile_color_picker_field(prev, cx);
            self.flush_pending_persist(cx);
        }
        self.reconcile_color_picker_field(target, cx);
        self.active_color_picker = Some(target);
        cx.notify();
    }

    fn apply_palette_color(
        &mut self,
        target: ColorPickerTarget,
        hex: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match target {
            ColorPickerTarget::Highlight(index) => {
                if let Some(rule) = self.config.highlighting.rules.get_mut(index) {
                    rule.color = hex.to_owned();
                    self.set_field_silently(FieldKey::HighlightColor(index), hex, cx);
                    self.active_color_picker = None;
                    self.focus_handle.focus(window, cx);
                    self.emit_change(ConfigSection::Highlighting, true, cx);
                }
            }
            ColorPickerTarget::Appearance(token) => {
                token.set(&mut self.config, hex.to_owned());
                self.set_field_silently(FieldKey::ColorToken(token), hex, cx);
                self.active_color_picker = None;
                self.focus_handle.focus(window, cx);
                self.refresh_theme(cx);
                self.emit_change(ConfigSection::Appearance, true, cx);
            }
        }
        cx.notify();
    }

    fn add_highlight_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next_index = self.config.highlighting.rules.len();
        let color = COLOR_PALETTE[next_index % COLOR_PALETTE.len()].1.to_owned();
        self.config.highlighting.rules.push(HighlightRule {
            name: format!("Rule {}", next_index + 1),
            pattern: r"\bINFO\b".to_owned(),
            color,
            case_sensitive: false,
        });
        self.active_color_picker = None;
        self.rebuild_section_fields(window, cx);
        if let Some(slot) = self.fields.get(&FieldKey::HighlightName(next_index)) {
            slot.state.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.scroll_table_to_bottom();
        self.emit_change(ConfigSection::Highlighting, true, cx);
        cx.notify();
    }

    fn move_highlight_rule(
        &mut self,
        index: usize,
        up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.config.highlighting.rules.len();
        let target = if up {
            if index == 0 {
                return;
            }
            index - 1
        } else {
            if index + 1 >= len {
                return;
            }
            index + 1
        };
        self.config.highlighting.rules.swap(index, target);
        self.active_color_picker = None;
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Highlighting, true, cx);
        cx.notify();
    }

    fn delete_highlight_rule(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.config.highlighting.rules.len() {
            return;
        }
        self.config.highlighting.rules.remove(index);
        self.active_color_picker = None;
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Highlighting, true, cx);
        cx.notify();
    }

    fn add_preset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next_index = self.config.search.presets.len();
        self.config.search.presets.push(Preset {
            name: format!("Preset {}", next_index + 1),
            pattern: Some("error".to_owned()),
            snippet: None,
            mode: SearchMode::Regex,
            highlight_match: true,
            match_case: PresetToggle::Leave,
            whole_word: PresetToggle::Leave,
            select_text: None,
        });
        self.rebuild_section_fields(window, cx);
        if let Some(slot) = self.fields.get(&FieldKey::PresetName(next_index)) {
            slot.state.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.scroll_table_to_bottom();
        self.emit_change(ConfigSection::Search, true, cx);
        cx.notify();
    }

    fn move_preset(&mut self, index: usize, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.config.search.presets.len();
        let target = if up {
            if index == 0 {
                return;
            }
            index - 1
        } else {
            if index + 1 >= len {
                return;
            }
            index + 1
        };
        self.config.search.presets.swap(index, target);
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Search, true, cx);
        cx.notify();
    }

    fn delete_preset(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.config.search.presets.len() {
            return;
        }
        self.config.search.presets.remove(index);
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Search, true, cx);
        cx.notify();
    }

    fn toggle_preset_kind(
        &mut self,
        index: usize,
        make_snippet: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(existing) = self.config.search.presets.get(index).cloned() else {
            return;
        };
        if existing.is_snippet() == make_snippet {
            return;
        }
        let mut candidate = existing;
        let current_expr = candidate
            .snippet
            .clone()
            .or(candidate.pattern.clone())
            .unwrap_or_default();
        if make_snippet {
            candidate.pattern = None;
            candidate.snippet = Some(if current_expr.is_empty() {
                "${1:term}$0".to_owned()
            } else {
                current_expr
            });
            candidate.select_text = None;
        } else {
            candidate.snippet = None;
            candidate.pattern = Some(current_expr);
        }
        if let Err(err) = validate_preset(&candidate) {
            self.field_errors.insert(FieldKey::PresetExpr(index), err);
            cx.notify();
            return;
        }
        self.config.search.presets[index] = candidate;
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Search, true, cx);
        cx.notify();
    }

    fn set_preset_mode(&mut self, index: usize, mode: SearchMode, cx: &mut Context<Self>) {
        let Some(mut candidate) = self.config.search.presets.get(index).cloned() else {
            return;
        };
        if candidate.mode == mode {
            return;
        }
        candidate.mode = mode;
        if let Err(err) = validate_preset(&candidate) {
            self.field_errors.insert(FieldKey::PresetExpr(index), err);
            cx.notify();
            return;
        }
        self.field_errors.remove(&FieldKey::PresetExpr(index));
        self.config.search.presets[index] = candidate;
        self.emit_change(ConfigSection::Search, true, cx);
        cx.notify();
    }

    fn cycle_preset_toggle(&mut self, index: usize, is_match_case: bool, cx: &mut Context<Self>) {
        let Some(mut candidate) = self.config.search.presets.get(index).cloned() else {
            return;
        };
        let next = |current| match current {
            PresetToggle::Leave => PresetToggle::On,
            PresetToggle::On => PresetToggle::Off,
            PresetToggle::Off => PresetToggle::Leave,
        };
        if is_match_case {
            candidate.match_case = next(candidate.match_case);
        } else {
            candidate.whole_word = next(candidate.whole_word);
        }
        if let Err(err) = validate_preset(&candidate) {
            self.field_errors.insert(FieldKey::PresetExpr(index), err);
            cx.notify();
            return;
        }
        self.field_errors.remove(&FieldKey::PresetExpr(index));
        self.config.search.presets[index] = candidate;
        self.emit_change(ConfigSection::Search, true, cx);
        cx.notify();
    }

    fn add_file_path_entry(
        &mut self,
        favorites: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let list = if favorites {
            &mut self.config.files.favorites
        } else {
            &mut self.config.files.startup
        };
        let next_index = list.len();
        list.push(String::new());
        self.rebuild_section_fields(window, cx);
        let key = if favorites {
            FieldKey::FavoritePath(next_index)
        } else {
            FieldKey::StartupPath(next_index)
        };
        if let Some(slot) = self.fields.get(&key) {
            slot.state.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.emit_change(ConfigSection::Files, true, cx);
        cx.notify();
    }

    fn delete_file_path_entry(
        &mut self,
        favorites: bool,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let list = if favorites {
            &mut self.config.files.favorites
        } else {
            &mut self.config.files.startup
        };
        if index >= list.len() {
            return;
        }
        list.remove(index);
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Files, true, cx);
        cx.notify();
    }

    fn open_new_binding_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_binding.is_some() {
            return;
        }
        let keys = cx.new(|cx| EditableTextState::new(StringStorage::default(), cx));
        let dropdown_filter = cx.new(|cx| EditableTextState::new(StringStorage::default(), cx));
        let dropdown_filter_version = dropdown_filter.read(cx).version();
        let filter_sub = cx.subscribe_in(
            &dropdown_filter,
            window,
            |this, state, _: &TextChanged, _, cx| {
                if let Some(draft) = &mut this.new_binding {
                    let version = state.read(cx).version();
                    if version == draft.dropdown_filter_version {
                        return;
                    }
                    draft.dropdown_filter_version = version;
                    draft.dropdown_highlighted = 0;
                    draft.dropdown_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }
            },
        );
        keys.read(cx).focus_handle(cx).focus(window, cx);
        self.new_binding = Some(NewBindingDraft {
            action_index: 0,
            context_index: 0,
            keys,
            open_dropdown: None,
            dropdown_filter,
            dropdown_filter_version,
            dropdown_highlighted: 0,
            dropdown_scroll: ScrollHandle::new(),
            action_trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            context_trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            error: None,
            _subscriptions: vec![filter_sub],
        });
        cx.notify();
    }

    fn clear_new_binding_dropdown_filter(draft: &mut NewBindingDraft, cx: &mut Context<Self>) {
        let version = draft.dropdown_filter.update(cx, |state, cx| {
            if !state.as_str().is_empty() {
                state.emplace("", cx);
            }
            state.version()
        });
        draft.dropdown_filter_version = version;
    }

    fn toggle_new_binding_dropdown(
        &mut self,
        kind: NewBindingDropdown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_same = self
            .new_binding
            .as_ref()
            .is_some_and(|draft| draft.open_dropdown == Some(kind));
        if is_same {
            self.close_new_binding_dropdown(window, cx);
            return;
        }
        let Some(draft) = &mut self.new_binding else {
            return;
        };
        draft.open_dropdown = Some(kind);
        Self::clear_new_binding_dropdown_filter(draft, cx);
        let selected = kind.selected_index(draft);
        draft.dropdown_highlighted = selected;
        draft.dropdown_scroll.set_offset(point(px(0.), px(0.)));
        draft.dropdown_scroll.scroll_to_item(selected);
        draft
            .dropdown_filter
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    fn dismiss_new_binding_dropdown(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.new_binding else {
            return;
        };
        if draft.open_dropdown.take().is_some() {
            Self::clear_new_binding_dropdown_filter(draft, cx);
            cx.notify();
        }
    }

    fn close_new_binding_dropdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.new_binding else {
            return;
        };
        if draft.open_dropdown.take().is_some() {
            Self::clear_new_binding_dropdown_filter(draft, cx);
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    fn select_new_binding_dropdown_option(
        &mut self,
        kind: NewBindingDropdown,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = &mut self.new_binding else {
            return;
        };
        match kind {
            NewBindingDropdown::Action => draft.action_index = index % Command::ALL.len(),
            NewBindingDropdown::Context => draft.context_index = index % KeyContext::ALL.len(),
        }
        draft.error = None;
        draft.open_dropdown = None;
        Self::clear_new_binding_dropdown_filter(draft, cx);
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn move_new_binding_dropdown_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.new_binding else {
            return;
        };
        let Some(kind) = draft.open_dropdown else {
            return;
        };
        let query = draft.dropdown_filter.read(cx).as_str().to_owned();
        let matches = kind.filtered_indices(&query);
        if matches.is_empty() {
            return;
        }
        let current = draft.dropdown_highlighted.min(matches.len() - 1);
        let next = (current as isize + delta).clamp(0, (matches.len() - 1) as isize) as usize;
        if next != draft.dropdown_highlighted {
            draft.dropdown_highlighted = next;
            draft.dropdown_scroll.scroll_to_item(next);
            cx.notify();
        }
    }

    fn confirm_highlighted_dropdown_option(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &self.new_binding else {
            return;
        };
        let Some(kind) = draft.open_dropdown else {
            return;
        };
        let query = draft.dropdown_filter.read(cx).as_str().to_owned();
        let matches = kind.filtered_indices(&query);
        let Some(&option_index) = matches.get(
            draft
                .dropdown_highlighted
                .min(matches.len().saturating_sub(1)),
        ) else {
            return;
        };
        self.select_new_binding_dropdown_option(kind, option_index, window, cx);
    }

    fn cancel_new_binding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_binding.take().is_some() {
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    fn commit_new_binding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.new_binding else {
            return;
        };
        let keys_str = draft.keys.read(cx).as_str().trim().to_owned();
        if keys_str.is_empty() {
            draft.error = Some("Enter a key sequence (e.g. secondary-k)".to_owned());
            cx.notify();
            return;
        }
        let action = Command::ALL[draft.action_index % Command::ALL.len()];
        let context = KeyContext::ALL[draft.context_index % KeyContext::ALL.len()];
        let mut candidate = self.config.clone();
        candidate.keyboard.bindings.push(Binding {
            keys: keys_str.clone(),
            context,
            action,
        });
        if let Err(err) = candidate.validate() {
            draft.error = Some(err.to_string());
            cx.notify();
            return;
        }
        if let Err(err) = keybindings(&candidate) {
            draft.error = Some(format!("Invalid keystroke: {err}"));
            cx.notify();
            return;
        }
        self.config.keyboard.bindings = candidate.keyboard.bindings;
        self.new_binding = None;
        self.refresh_theme(cx);
        self.rebuild_section_fields(window, cx);
        self.scroll_table_to_bottom();
        self.emit_change(ConfigSection::Keyboard, true, cx);
        cx.notify();
    }

    fn move_binding(
        &mut self,
        index: usize,
        target: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let len = self.config.keyboard.bindings.len();
        if index >= len || target >= len || index == target {
            return;
        }
        self.config.keyboard.bindings.swap(index, target);
        self.refresh_theme(cx);
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Keyboard, true, cx);
        cx.notify();
    }

    fn delete_binding(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.config.keyboard.bindings.len() {
            return;
        }
        self.config.keyboard.bindings.remove(index);
        self.refresh_theme(cx);
        self.rebuild_section_fields(window, cx);
        self.emit_change(ConfigSection::Keyboard, true, cx);
        cx.notify();
    }

    fn step_f32(
        &mut self,
        key: FieldKey,
        delta: f32,
        bounds: std::ops::RangeInclusive<f32>,
        decimals: usize,
        field: impl FnOnce(&mut Config) -> &mut f32,
        cx: &mut Context<Self>,
    ) {
        let section = self.active_section.config_section();
        let factor = 10f32.powi(decimals as i32);
        let slot = field(&mut self.config);
        let next = ((*slot + delta) * factor).round() / factor;
        let next = next.clamp(*bounds.start(), *bounds.end());
        *slot = next;
        let formatted = if decimals == 0 {
            format_float(next)
        } else {
            format!("{next:.decimals$}")
        };
        self.set_field_silently(key, &formatted, cx);
        if section == ConfigSection::Appearance {
            self.refresh_theme(cx);
        }
        self.emit_change(section, true, cx);
        cx.notify();
    }

    fn step_usize(
        &mut self,
        key: FieldKey,
        delta: isize,
        bounds: std::ops::RangeInclusive<usize>,
        field: impl FnOnce(&mut Config) -> &mut usize,
        cx: &mut Context<Self>,
    ) {
        let section = self.active_section.config_section();
        let slot = field(&mut self.config);
        let next = (*slot as isize + delta).clamp(*bounds.start() as isize, *bounds.end() as isize)
            as usize;
        *slot = next;
        self.set_field_silently(key, &next.to_string(), cx);
        self.emit_change(section, true, cx);
        cx.notify();
    }

    fn step_u64(
        &mut self,
        key: FieldKey,
        delta: i64,
        bounds: std::ops::RangeInclusive<u64>,
        field: impl FnOnce(&mut Config) -> &mut u64,
        cx: &mut Context<Self>,
    ) {
        let section = self.active_section.config_section();
        let slot = field(&mut self.config);
        let next =
            (*slot as i64 + delta).clamp(*bounds.start() as i64, *bounds.end() as i64) as u64;
        *slot = next;
        self.set_field_silently(key, &next.to_string(), cx);
        self.emit_change(section, true, cx);
        cx.notify();
    }

    fn build_field_text_input(
        &self,
        id: impl Into<ElementId>,
        selector: String,
        state: &Entity<EditableTextState>,
        placeholder: &'static str,
        placeholder_color: Hsla,
        mono: bool,
    ) -> EditableTextElement {
        let t = &self.theme;
        text_input(id)
            .debug_selector(move || selector.clone())
            .key_context(format!("{DEFAULT_INPUT_CONTEXT} Settings").as_str())
            .state(state.downgrade())
            .placeholder(placeholder)
            .caret_color(t.accent)
            .placeholder_color(placeholder_color)
            .font(if mono {
                t.mono_font_spec()
            } else {
                t.ui_font_spec()
            })
            .text_size(t.small_size)
            .line_height(relative(1.35))
            .min_w_0()
            .w_full()
            .whitespace_nowrap()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_field_input(
        &self,
        id: impl Into<ElementId>,
        selector: String,
        key: FieldKey,
        placeholder: &'static str,
        mono: bool,
        width: Option<Pixels>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let slot = self.fields.get(&key);
        let invalid = self.field_errors.contains_key(&key);
        let focused = slot.is_some_and(|s| s.state.read(cx).focus_handle(cx).is_focused(window));
        let border = if invalid {
            t.danger
        } else if focused {
            t.accent_border
        } else {
            t.border
        };

        let box_selector = format!("{selector}-box");
        let mut box_el = div()
            .debug_selector(move || box_selector.clone())
            .h(CONTROL_HEIGHT)
            .px_2()
            .rounded_md()
            .bg(t.background)
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .flex()
            .items_center()
            .when_some(width, |el, w| el.w(w).flex_shrink_0())
            .when(width.is_none(), |el| el.flex_1().min_w_0());

        if let Some(slot) = slot {
            let state = slot.state.clone();
            box_el = box_el
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, window, cx| {
                        state.read(cx).focus_handle(cx).focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(self.build_field_text_input(
                    id,
                    selector,
                    &slot.state,
                    placeholder,
                    t.muted,
                    mono,
                ));
        }
        box_el
    }

    fn render_preset_select_input(
        &self,
        index: usize,
        has_warning: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let key = FieldKey::PresetSelectText(index);
        let slot = self.fields.get(&key);
        let is_empty = slot.is_none_or(|s| s.state.read(cx).as_str().is_empty());
        let focused = slot.is_some_and(|s| s.state.read(cx).focus_handle(cx).is_focused(window));
        let optional_empty = is_empty && !focused && !has_warning;
        let border = if focused {
            t.accent_border
        } else if has_warning {
            t.warning.opacity(0.75)
        } else {
            t.border
        };
        let tip_theme = t.clone();

        let mut box_el = div()
            .id(("preset-select-box", index))
            .debug_selector(move || format!("settings-preset-select-{index}-box"))
            .w(PRESET_SELECT_TEXT_WIDTH)
            .h(CONTROL_HEIGHT)
            .flex_shrink_0()
            .pl_2()
            .when(is_empty, |el| el.pr_1())
            .when(!is_empty, |el| el.pr_2())
            .rounded_md()
            .bg(t.background)
            .border_1()
            .border_color(border)
            .when(optional_empty, |el| {
                let hover_bg = t.hover.opacity(0.35);
                let hover_border = t.muted.opacity(0.65);
                el.border_dashed()
                    .hover(move |s| s.bg(hover_bg).border_color(hover_border))
            })
            .overflow_hidden()
            .flex()
            .items_center()
            .gap_1p5()
            .tooltip_show_delay(TOOLTIP_DELAY)
            .tooltip(move |_, cx| {
                Tooltip::view(
                    "Optional: pattern text to pre-select when applied",
                    None,
                    tip_theme.clone(),
                    cx,
                )
            });

        if let Some(slot) = slot {
            let state = slot.state.clone();
            let placeholder_color = if optional_empty {
                t.muted.opacity(0.8)
            } else {
                t.muted
            };
            let input = self.build_field_text_input(
                ("preset-select", index),
                format!("settings-preset-select-{index}"),
                &slot.state,
                PRESET_SELECT_TEXT_PLACEHOLDER,
                placeholder_color,
                true,
            );
            box_el = box_el
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, window, cx| {
                        state.read(cx).focus_handle(cx).focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(div().flex_1().min_w_0().overflow_hidden().child(input))
                .when(is_empty, |el| {
                    el.child(
                        div()
                            .debug_selector(move || {
                                format!("settings-preset-select-optional-{index}")
                            })
                            .flex_shrink_0()
                            .px_1p5()
                            .py_0p5()
                            .rounded_sm()
                            .bg(t.elevated)
                            .font(t.ui_font_spec())
                            .text_size(px(10.0))
                            .text_color(t.muted.opacity(0.85))
                            .child("Optional"),
                    )
                });
        }
        box_el
    }

    fn render_stepper(
        &self,
        id_prefix: &'static str,
        key: FieldKey,
        width: Pixels,
        on_step: impl Fn(&mut Self, i8, &mut Context<Self>) + Clone + 'static,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let err = self.field_errors.get(&key).cloned();
        let on_dec = on_step.clone();
        let on_inc = on_step;
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id(format!("{id_prefix}-dec"))
                            .debug_selector(move || format!("settings-{id_prefix}-dec"))
                            .size(px(26.0))
                            .rounded_md()
                            .border_1()
                            .border_color(t.border)
                            .bg(t.elevated)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover({
                                let hover = t.hover;
                                move |s| s.bg(hover)
                            })
                            .child(Icon::Minus.element(px(12.0), t.muted))
                            .on_click(cx.listener(move |this, _, _, cx| on_dec(this, -1, cx))),
                    )
                    .child(self.render_field_input(
                        format!("{id_prefix}-input"),
                        format!("settings-{id_prefix}-input"),
                        key,
                        "",
                        true,
                        Some(width),
                        window,
                        cx,
                    ))
                    .child(
                        div()
                            .id(format!("{id_prefix}-inc"))
                            .debug_selector(move || format!("settings-{id_prefix}-inc"))
                            .size(px(26.0))
                            .rounded_md()
                            .border_1()
                            .border_color(t.border)
                            .bg(t.elevated)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover({
                                let hover = t.hover;
                                move |s| s.bg(hover)
                            })
                            .child(Icon::Plus.element(px(12.0), t.muted))
                            .on_click(cx.listener(move |this, _, _, cx| on_inc(this, 1, cx))),
                    ),
            )
            .when_some(err, |el, message| {
                el.child(
                    div()
                        .text_size(t.xs_size)
                        .text_color(t.danger)
                        .child(message),
                )
            })
    }

    fn render_palette_strip(
        &self,
        target: ColorPickerTarget,
        current_hex: &str,
        show_bottom_border: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let field_key = target.field_key();
        let color_err = self.field_errors.get(&field_key).cloned();
        let is_highlight = matches!(target, ColorPickerTarget::Highlight(_));

        let mut swatches = div()
            .debug_selector(|| "settings-color-palette-swatches".into())
            .min_w_0()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_1p5()
            .child(
                div()
                    .text_size(t.xs_size)
                    .text_color(t.muted)
                    .mr_1()
                    .child("Palette:"),
            );

        for (name, hex) in COLOR_PALETTE {
            let selected = current_hex.eq_ignore_ascii_case(hex);
            let color = config::color(hex)
                .map(|c| rgb_to_hsla(rgb(c)))
                .unwrap_or(t.accent);
            let tip_theme = t.clone();
            let tip_label = SharedString::from(format!("{name} · {hex}"));
            let hex_owned = (*hex).to_owned();
            let swatch_id = format!("swatch-{hex}");
            let selector = format!("settings-palette-swatch-{}", &hex[1..]);
            swatches = swatches.child(
                div()
                    .id(swatch_id)
                    .debug_selector(move || selector.clone())
                    .size(px(22.0))
                    .rounded_md()
                    .bg(color)
                    .border_2()
                    .border_color(if selected {
                        t.foreground
                    } else {
                        t.border.opacity(0.6)
                    })
                    .cursor_pointer()
                    .hover({
                        let fg = t.foreground;
                        move |s| s.border_color(fg)
                    })
                    .tooltip_show_delay(TOOLTIP_DELAY)
                    .tooltip(move |_, cx| {
                        Tooltip::view(tip_label.clone(), None, tip_theme.clone(), cx)
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_palette_color(target, &hex_owned, window, cx);
                    })),
            );
        }

        let hex_input = self
            .render_field_input(
                target.hex_input_id(),
                target.hex_input_selector(),
                field_key,
                "#RRGGBB",
                true,
                Some(COLOR_HEX_INPUT_WIDTH),
                window,
                cx,
            )
            .on_action(
                cx.listener(move |this, _: &input_actions::Enter, window, cx| {
                    if !this.field_errors.contains_key(&field_key) {
                        this.close_color_picker(window, cx);
                    }
                }),
            );

        let main_row = div()
            .debug_selector(|| "settings-color-palette-row".into())
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(swatches)
            .child(hex_input);

        div()
            .debug_selector(|| "settings-color-palette".into())
            .flex_shrink_0()
            .when(is_highlight, |el| el.px_3p5())
            .when(!is_highlight, |el| el.px_3())
            .py_2()
            .bg(t.elevated)
            .when(show_bottom_border, |el| {
                el.border_b_1().border_color(t.border)
            })
            .flex()
            .flex_col()
            .gap_1p5()
            .child(main_row)
            .when_some(color_err, |el, msg| {
                el.child(
                    div()
                        .debug_selector(|| "settings-color-palette-error".into())
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_1()
                        .text_size(t.xs_size)
                        .text_color(t.danger)
                        .child(Icon::AlertTriangle.element(px(11.0), t.danger))
                        .child(msg),
                )
            })
    }

    fn render_header(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let dir_label = self
            .config_dir
            .as_ref()
            .map(|dir| compact_path_display(dir))
            .unwrap_or_else(|| "In-memory only".to_owned());
        let dir_tooltip = self
            .config_dir
            .as_ref()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|| "Changes apply live for this session".to_owned());
        let tip_theme = t.clone();
        let sidebar_tip = if self.sidebar_collapsed {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        };
        let show_window_controls = should_show_windows_window_controls(window);
        let header_left_padding = if cfg!(target_os = "macos") && !window.is_fullscreen() {
            px(80.0)
        } else {
            px(12.0)
        };

        div()
            .debug_selector(|| "settings-header".into())
            .h(px(46.0))
            .pl(header_left_padding)
            .when(!show_window_controls, |header| header.pr_3())
            .window_control_area(WindowControlArea::Drag)
            .flex_shrink_0()
            .bg(t.elevated)
            .border_b_1()
            .border_color(t.border)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        icon_button(
                            "settings-sidebar-toggle",
                            Icon::PanelLeft,
                            sidebar_tip,
                            None,
                            if self.sidebar_collapsed {
                                ButtonTone::Active
                            } else {
                                ButtonTone::Ghost
                            },
                            t,
                        )
                        .debug_selector(|| "settings-sidebar-toggle".into())
                        .size(CONTROL_HEIGHT)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                    )
                    .child(Icon::Settings.element(ICON_SM, t.accent))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.foreground)
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .id("settings-config-dir")
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .bg(t.background)
                            .border_1()
                            .border_color(t.border)
                            .font(t.mono_font_spec())
                            .text_size(t.xs_size)
                            .text_color(t.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .max_w(px(260.0))
                            .child(dir_label)
                            .tooltip_show_delay(TOOLTIP_DELAY)
                            .tooltip(move |_, cx| {
                                Tooltip::view(dir_tooltip.clone(), None, tip_theme.clone(), cx)
                            }),
                    ),
            )
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap_3()
                    .flex_shrink_0()
                    .when(
                        !self.field_errors.is_empty() || self.status_notice.is_some(),
                        |right| {
                            right.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_shrink_0()
                                    .when(!self.field_errors.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .bg(t.danger_subtle)
                                                .border_1()
                                                .border_color(t.danger.opacity(0.45))
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .text_size(t.xs_size)
                                                .text_color(t.danger)
                                                .child(
                                                    Icon::AlertTriangle.element(px(12.0), t.danger),
                                                )
                                                .child(format!(
                                                    "{} invalid",
                                                    self.field_errors.len()
                                                )),
                                        )
                                    })
                                    .when(self.field_errors.is_empty(), |el| {
                                        el.when_some(
                                            self.status_notice.clone(),
                                            |el, (tone, message)| {
                                                let (icon, color) = match tone {
                                                    StatusTone::Success => (Icon::Check, t.accent),
                                                    StatusTone::Warning => {
                                                        (Icon::AlertTriangle, t.warning)
                                                    }
                                                    StatusTone::Error => {
                                                        (Icon::AlertTriangle, t.danger)
                                                    }
                                                };
                                                el.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .text_size(t.xs_size)
                                                        .text_color(color)
                                                        .child(icon.element(px(12.0), color))
                                                        .child(message),
                                                )
                                            },
                                        )
                                    }),
                            )
                        },
                    )
                    .when(show_window_controls, |right| {
                        right.child(WindowsWindowControls::new(t))
                    }),
            )
    }

    fn render_sidebar(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let collapsed = self.sidebar_collapsed;
        let width = if collapsed {
            px(SIDEBAR_COLLAPSED_WIDTH)
        } else {
            px(SIDEBAR_EXPANDED_WIDTH)
        };

        let mut sidebar = div()
            .debug_selector(|| "settings-sidebar".into())
            .w(width)
            .h_full()
            .flex_shrink_0()
            .bg(t.background)
            .border_r_1()
            .border_color(t.border)
            .py_2()
            .when(collapsed, |el| el.px_1p5())
            .when(!collapsed, |el| el.px_2())
            .flex()
            .flex_col()
            .gap_1();

        for &section in SettingsSection::ALL {
            let active = self.active_section == section;
            let icon = section.icon();
            let label = section.label();
            let count = self.section_badge_count(section);
            let key_name = section.key_name();
            let selector = format!("settings-nav-{key_name}");
            let tip_theme = t.clone();
            let tip_label = if let Some(n) = count {
                format!("{label} ({n})")
            } else {
                label.to_owned()
            };
            let hover = t.hover;
            let fg = t.foreground;

            let item = div()
                .id(format!("settings-nav-{key_name}"))
                .debug_selector(move || selector.clone())
                .h(px(34.0))
                .rounded_md()
                .border_1()
                .border_color(if active {
                    t.accent_border
                } else {
                    gpui::transparent_black()
                })
                .bg(if active {
                    t.accent_subtle
                } else {
                    gpui::transparent_black()
                })
                .text_color(if active { t.accent } else { t.muted })
                .flex()
                .items_center()
                .when(collapsed, |el| el.justify_center())
                .when(!collapsed, |el| el.px_2p5().gap_2p5())
                .cursor_pointer()
                .hover(move |s| {
                    if active {
                        s
                    } else {
                        s.bg(hover).text_color(fg)
                    }
                })
                .child(icon.element(ICON_SM, if active { t.accent } else { t.muted }))
                .when(!collapsed, |el| {
                    el.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.small_size)
                            .font_weight(if active {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .child(label),
                    )
                    .when_some(count, |el, n| {
                        el.child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .bg(if active {
                                    t.background.opacity(0.6)
                                } else {
                                    t.elevated
                                })
                                .font(t.mono_font_spec())
                                .text_size(px(10.0))
                                .text_color(if active { t.accent } else { t.muted })
                                .child(n.to_string()),
                        )
                    })
                })
                .when(collapsed, |el| {
                    el.tooltip_show_delay(TOOLTIP_DELAY).tooltip(move |_, cx| {
                        Tooltip::view(tip_label.clone(), None, tip_theme.clone(), cx)
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_section(section, window, cx);
                }));

            sidebar = sidebar.child(item);
        }

        sidebar
    }

    fn section_badge_count(&self, section: SettingsSection) -> Option<usize> {
        match section {
            SettingsSection::Patterns => Some(self.config.search.presets.len()),
            SettingsSection::Highlighting => Some(self.config.highlighting.rules.len()),
            SettingsSection::Keyboard => Some(self.config.keyboard.bindings.len()),
            _ => None,
        }
    }

    fn render_section_header(
        &self,
        section: SettingsSection,
        right: Option<AnyElement>,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let key_name = section.key_name();
        let reset_tip_theme = t.clone();
        let reset_tooltip = SharedString::from(format!("Reset {} to defaults", section.label()));
        let reset_group = SharedString::from(format!("settings-reset-{key_name}"));
        let reset_hover_bg = t.hover;
        let reset_hover_fg = t.foreground;
        let reset_icon = Icon::RotateCcw.element(ICON_XS, t.muted);

        let reset_button = div()
            .id(format!("settings-reset-{key_name}"))
            .group(reset_group.clone())
            .debug_selector(|| "settings-reset-section".into())
            .size(px(20.0))
            .flex_shrink_0()
            .rounded_sm()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(reset_hover_bg))
            .child(reset_icon.group_hover(reset_group, move |s| s.text_color(reset_hover_fg)))
            .tooltip_show_delay(TOOLTIP_DELAY)
            .tooltip(move |_, cx| {
                Tooltip::view(reset_tooltip.clone(), None, reset_tip_theme.clone(), cx)
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.reset_active_section(window, cx);
            }));

        div()
            .debug_selector(move || format!("settings-section-header-{key_name}"))
            .flex_shrink_0()
            .pb_3()
            .border_b_1()
            .border_color(t.border)
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .debug_selector(move || format!("settings-section-title-row-{key_name}"))
                    .min_h(CONTROL_HEIGHT)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .min_w_0()
                                    .child(reset_button)
                                    .child(
                                        div()
                                            .debug_selector(move || {
                                                format!("settings-section-title-{key_name}")
                                            })
                                            .text_size(px(15.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(t.foreground)
                                            .child(section.label()),
                                    ),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded_sm()
                                    .bg(t.background)
                                    .border_1()
                                    .border_color(t.border)
                                    .font(t.mono_font_spec())
                                    .text_size(t.xs_size)
                                    .text_color(t.muted)
                                    .child(section.config_section().file_name()),
                            ),
                    )
                    .when_some(right, |el, extra| el.child(extra)),
            )
            .child(
                div()
                    .text_size(t.xs_size)
                    .text_color(t.muted)
                    .child(section.description()),
            )
    }

    fn render_primary_action_button(
        &self,
        id: impl Into<ElementId>,
        selector: &'static str,
        icon: Icon,
        label: &'static str,
        disabled: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let (bg, border, fg) = if disabled {
            (t.elevated, t.border, t.muted)
        } else {
            (t.accent, t.accent, t.on_accent)
        };
        let mut button = div()
            .id(id)
            .debug_selector(move || selector.into())
            .h(CONTROL_HEIGHT)
            .px_2p5()
            .rounded_md()
            .border_1()
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .text_size(t.xs_size)
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .when(disabled, |el| el.opacity(0.6))
            .child(icon.element(px(12.0), fg))
            .child(label);
        if !disabled {
            let hover_bg = t.accent.opacity(0.88);
            button = button
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(on_click);
        }
        button
    }

    fn render_table_header_bar(&self) -> Div {
        let t = &self.theme;
        div()
            .h(px(34.0))
            .px_3p5()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .text_size(t.xs_size)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.muted)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_scrollable_table(
        &self,
        table_selector: &'static str,
        scroll_id: &'static str,
        vscroll_selector: &'static str,
        dimmed: bool,
        header: Div,
        rows: Vec<AnyElement>,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let mut rows_body = div()
            .id(scroll_id)
            .debug_selector(move || scroll_id.into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.table_scroll)
            .flex()
            .flex_col();
        for row in rows {
            rows_body = rows_body.child(row);
        }

        let header_row = div()
            .flex_shrink_0()
            .bg(t.elevated)
            .border_b_1()
            .border_color(t.border)
            .flex()
            .flex_row()
            .items_center()
            .child(header)
            .child(div().w(px(DEFAULT_SCROLLBAR_WIDTH)).flex_shrink_0());

        let view = cx.entity().downgrade();
        let scrollbar = vertical_scrollbar_rail(
            ScrollbarSource::ScrollHandle(self.table_scroll.clone()),
            self.table_vscroll_state.clone(),
            self.table_scrollbar_drag.is_some(),
            true,
            DEFAULT_SCROLLBAR_WIDTH,
            vscroll_selector,
            t.clone(),
            move |pos, _window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.handle_table_scrollbar_press(pos, cx);
                });
            },
        );

        let body_row = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_row()
            .child(rows_body)
            .child(scrollbar);

        div()
            .debug_selector(move || table_selector.into())
            .flex_1()
            .min_h_0()
            .rounded_lg()
            .border_1()
            .border_color(t.border)
            .bg(t.background)
            .overflow_hidden()
            .flex()
            .flex_col()
            .when(dimmed, |el| el.opacity(0.65))
            .child(header_row)
            .child(body_row)
    }

    fn render_card_shell(&self, title: &'static str) -> Div {
        let t = &self.theme;
        div()
            .rounded_lg()
            .border_1()
            .border_color(t.border)
            .bg(t.background)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(32.0))
                    .px_3()
                    .bg(t.elevated)
                    .border_b_1()
                    .border_color(t.border)
                    .flex()
                    .items_center()
                    .text_size(t.xs_size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.muted)
                    .child(title),
            )
    }

    fn render_card(&self, title: &'static str, rows: Vec<AnyElement>) -> Div {
        let t = &self.theme;
        let mut card = self.render_card_shell(title);
        let len = rows.len();
        for (idx, row) in rows.into_iter().enumerate() {
            card = card.child(
                div()
                    .px_3()
                    .py_2()
                    .when(idx + 1 < len, |el| {
                        el.border_b_1().border_color(t.border.opacity(0.6))
                    })
                    .child(row),
            );
        }
        card
    }

    fn render_setting_row(
        &self,
        label: &'static str,
        description: &'static str,
        control: AnyElement,
    ) -> AnyElement {
        let t = &self.theme;
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_size(t.small_size)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.foreground)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(t.xs_size)
                            .text_color(t.muted)
                            .child(description),
                    ),
            )
            .child(control)
            .into_any_element()
    }

    fn render_highlighting_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let enabled = self.config.highlighting.enabled;
        let rule_count = self.config.highlighting.rules.len();

        let header_controls = div()
            .debug_selector(|| "settings-hl-controls".into())
            .flex()
            .items_center()
            .gap_3()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(t.small_size)
                            .text_color(if enabled { t.foreground } else { t.muted })
                            .child("Enabled"),
                    )
                    .child(
                        toggle_switch("settings-hl-enabled", enabled, t)
                            .debug_selector(|| "settings-hl-enabled".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.config.highlighting.enabled =
                                    !this.config.highlighting.enabled;
                                this.emit_change(ConfigSection::Highlighting, true, cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(self.render_primary_action_button(
                "settings-hl-add",
                "settings-hl-add",
                Icon::Plus,
                "Add Rule",
                false,
                cx.listener(|this, _, window, cx| {
                    this.add_highlight_rule(window, cx);
                }),
            ))
            .into_any_element();

        let table_header = self
            .render_table_header_bar()
            .gap_2p5()
            .child(
                div()
                    .debug_selector(|| "settings-hl-col-color".into())
                    .w(HIGHLIGHT_COLOR_COL_WIDTH)
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_start()
                    .child("Color"),
            )
            .child(div().w(px(120.0)).flex_shrink_0().child("Name"))
            .child(div().flex_1().min_w_0().child("Pattern (Regex)"))
            .child(
                div()
                    .w(px(40.0))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child("Case"),
            )
            .child(
                div()
                    .w(ROW_ACTIONS_COL_WIDTH)
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .child("Actions"),
            );

        let mut rows: Vec<AnyElement> = Vec::new();
        if rule_count == 0 {
            rows.push(
                div()
                    .flex_shrink_0()
                    .py_6()
                    .px_4()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .text_size(t.small_size)
                    .text_color(t.muted)
                    .child("No highlight rules configured.")
                    .child("Click \"Add Rule\" above to highlight matching log lines.")
                    .into_any_element(),
            );
        }

        for (index, rule) in self.config.highlighting.rules.iter().enumerate() {
            let picker_target = ColorPickerTarget::Highlight(index);
            let picker_open = self.active_color_picker == Some(picker_target);
            let pattern_err = self
                .field_errors
                .get(&FieldKey::HighlightPattern(index))
                .cloned();
            let case_sensitive = rule.case_sensitive;
            let is_first = index == 0;
            let is_last = index + 1 == rule_count;
            let tip_theme = t.clone();
            let tip_label = SharedString::from(format!("Pick highlight color · {}", rule.color));
            let case_tip_theme = t.clone();

            let row = div()
                .debug_selector(move || format!("settings-hl-row-{index}"))
                .px_3p5()
                .py_2p5()
                .flex_shrink_0()
                .border_b_1()
                .border_color(t.border.opacity(0.6))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .debug_selector(move || format!("settings-hl-color-cell-{index}"))
                                .w(HIGHLIGHT_COLOR_COL_WIDTH)
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_start()
                                .child(
                                    color_swatch_badge(
                                        ("hl-color-swatch", index),
                                        &rule.color,
                                        picker_open,
                                        t,
                                    )
                                    .debug_selector(move || {
                                        format!("settings-hl-color-swatch-{index}")
                                    })
                                    .tooltip_show_delay(TOOLTIP_DELAY)
                                    .tooltip(move |_, cx| {
                                        Tooltip::view(
                                            tip_label.clone(),
                                            None,
                                            tip_theme.clone(),
                                            cx,
                                        )
                                    })
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.toggle_color_picker(picker_target, window, cx);
                                        },
                                    )),
                                ),
                        )
                        .child(self.render_field_input(
                            ("hl-name", index),
                            format!("settings-hl-name-{index}"),
                            FieldKey::HighlightName(index),
                            "Name",
                            false,
                            Some(px(120.0)),
                            window,
                            cx,
                        ))
                        .child(self.render_field_input(
                            ("hl-pattern", index),
                            format!("settings-hl-pattern-{index}"),
                            FieldKey::HighlightPattern(index),
                            "Regex pattern…",
                            true,
                            None,
                            window,
                            cx,
                        ))
                        .child(
                            div()
                                .w(px(40.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .id(("hl-case", index))
                                        .debug_selector(move || format!("settings-hl-case-{index}"))
                                        .size(CONTROL_HEIGHT)
                                        .rounded_md()
                                        .border_1()
                                        .border_color(if case_sensitive {
                                            t.accent_border
                                        } else {
                                            gpui::transparent_black()
                                        })
                                        .bg(if case_sensitive {
                                            t.accent_subtle
                                        } else {
                                            gpui::transparent_black()
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover({
                                            let hover = t.hover;
                                            let active_bg = t.accent_subtle;
                                            move |s| {
                                                s.bg(if case_sensitive { active_bg } else { hover })
                                            }
                                        })
                                        .child(Icon::CaseSensitive.element(
                                            px(14.0),
                                            if case_sensitive { t.accent } else { t.muted },
                                        ))
                                        .tooltip_show_delay(TOOLTIP_DELAY)
                                        .tooltip(move |_, cx| {
                                            Tooltip::view(
                                                if case_sensitive {
                                                    "Case sensitive: On"
                                                } else {
                                                    "Case sensitive: Off"
                                                },
                                                None,
                                                case_tip_theme.clone(),
                                                cx,
                                            )
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(r) =
                                                this.config.highlighting.rules.get_mut(index)
                                            {
                                                r.case_sensitive = !r.case_sensitive;
                                                this.emit_change(
                                                    ConfigSection::Highlighting,
                                                    true,
                                                    cx,
                                                );
                                                cx.notify();
                                            }
                                        })),
                                ),
                        )
                        .child(
                            self.render_reorder_delete_buttons(
                                "hl",
                                index,
                                "rule",
                                is_first,
                                is_last,
                                cx.listener(move |this, _, window, cx| {
                                    this.move_highlight_rule(index, true, window, cx);
                                }),
                                cx.listener(move |this, _, window, cx| {
                                    this.move_highlight_rule(index, false, window, cx);
                                }),
                                cx.listener(move |this, _, window, cx| {
                                    this.delete_highlight_rule(index, window, cx);
                                }),
                            )
                            .w(ROW_ACTIONS_COL_WIDTH)
                            .flex_shrink_0()
                            .justify_end(),
                        ),
                )
                .when_some(pattern_err, |el, msg| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_size(t.xs_size)
                            .text_color(t.danger)
                            .child(Icon::AlertTriangle.element(px(11.0), t.danger))
                            .child(msg),
                    )
                });

            rows.push(row.into_any_element());
            if picker_open {
                rows.push(
                    self.render_palette_strip(picker_target, &rule.color, true, window, cx)
                        .into_any_element(),
                );
            }
        }

        let table = self.render_scrollable_table(
            "settings-hl-table",
            "settings-hl-rows-scroll",
            "settings-hl-vscroll",
            !enabled,
            table_header,
            rows,
            cx,
        );

        div()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_section_header(
                SettingsSection::Highlighting,
                Some(header_controls),
                cx,
            ))
            .child(table)
            .child(
                div()
                    .debug_selector(|| "settings-hl-footer".into())
                    .flex_shrink_0()
                    .text_size(t.xs_size)
                    .text_color(t.muted)
                    .child("Rules are evaluated top-to-bottom; the first matching regex determines the line text color."),
            )
    }

    fn render_appearance_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;

        let typography_card = self.render_card(
            "Typography",
            vec![
                self.render_setting_row(
                    "UI font family",
                    "Sans-serif font used for chrome, menus, and tooltips",
                    self.render_field_input(
                        "ui-font-family",
                        "settings-ui-font-family".into(),
                        FieldKey::UiFontFamily,
                        "SF Pro Text",
                        false,
                        Some(px(210.0)),
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "UI font size",
                    "Base interface font size in pixels (8–32)",
                    self.render_stepper(
                        "ui-font-size",
                        FieldKey::UiFontSize,
                        px(62.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::UiFontSize,
                                f32::from(dir),
                                8.0..=32.0,
                                0,
                                |c| &mut c.appearance.ui_font_size,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Log monospace font",
                    "Fixed-width font used for log lines and patterns",
                    self.render_field_input(
                        "mono-font-family",
                        "settings-mono-font-family".into(),
                        FieldKey::FontFamily,
                        "JetBrains Mono",
                        true,
                        Some(px(210.0)),
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Log font size",
                    "Base log row font size in pixels (8–32)",
                    self.render_stepper(
                        "mono-font-size",
                        FieldKey::FontSize,
                        px(62.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::FontSize,
                                f32::from(dir),
                                8.0..=32.0,
                                0,
                                |c| &mut c.appearance.font_size,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Text selection opacity",
                    "Alpha opacity applied to inline text selection (0.00–1.00)",
                    self.render_stepper(
                        "text-sel-opacity",
                        FieldKey::TextSelectionOpacity,
                        px(68.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::TextSelectionOpacity,
                                f32::from(dir) * 0.05,
                                0.0..=1.0,
                                2,
                                |c| &mut c.appearance.text_selection_opacity,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
            ],
        );

        let mut color_table = self.render_card_shell("Theme Colors");

        let pairs: Vec<&[AppearanceColorField]> = AppearanceColorField::ALL.chunks(2).collect();
        let pair_count = pairs.len();
        for (row_idx, pair) in pairs.into_iter().enumerate() {
            let active_in_row = pair.iter().copied().find(|&token| {
                self.active_color_picker == Some(ColorPickerTarget::Appearance(token))
            });
            let mut row = div()
                .debug_selector(move || format!("settings-color-row-{row_idx}"))
                .px_3()
                .py_2()
                .when(row_idx + 1 < pair_count || active_in_row.is_some(), |el| {
                    el.border_b_1().border_color(t.border.opacity(0.6))
                })
                .flex()
                .items_center()
                .gap_4();

            for &token in pair {
                let current_hex = token.get(&self.config);
                let target = ColorPickerTarget::Appearance(token);
                let picker_open = self.active_color_picker == Some(target);
                let token_id = token.id();
                let tip_theme = t.clone();
                let tip_label = SharedString::from(format!("Pick color · {current_hex}"));

                row = row.child(
                    div()
                        .debug_selector(move || format!("settings-color-item-{token_id}"))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_start()
                        .gap_2()
                        .child(
                            color_swatch_badge(
                                format!("color-swatch-{token_id}"),
                                current_hex,
                                picker_open,
                                t,
                            )
                            .debug_selector(move || format!("settings-color-swatch-{token_id}"))
                            .tooltip_show_delay(TOOLTIP_DELAY)
                            .tooltip(move |_, cx| {
                                Tooltip::view(tip_label.clone(), None, tip_theme.clone(), cx)
                            })
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.toggle_color_picker(target, window, cx);
                                },
                            )),
                        )
                        .child(
                            div()
                                .debug_selector(move || format!("settings-color-label-{token_id}"))
                                .text_size(t.small_size)
                                .text_color(t.foreground)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(token.label()),
                        ),
                );
            }

            color_table = color_table.child(row);
            if let Some(active_token) = active_in_row {
                color_table = color_table.child(self.render_palette_strip(
                    ColorPickerTarget::Appearance(active_token),
                    active_token.get(&self.config),
                    row_idx + 1 < pair_count,
                    window,
                    cx,
                ));
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_section_header(SettingsSection::Appearance, None, cx))
            .child(typography_card)
            .child(color_table)
    }

    fn render_viewer_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let v = &self.config.viewer;
        let line_numbers = v.line_numbers;
        let show_overview = v.show_overview;
        let follow = v.follow;
        let include_bookmarks = v.include_bookmarks;
        let copy_on_select = v.copy_on_select;

        let display_card = self.render_card(
            "Display",
            vec![
                self.render_setting_row(
                    "Show line numbers",
                    "Display sticky line number gutter on both log panes",
                    toggle_switch("viewer-line-numbers", line_numbers, t)
                        .debug_selector(|| "settings-viewer-line-numbers".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.viewer.line_numbers = !this.config.viewer.line_numbers;
                            this.emit_change(ConfigSection::Viewer, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Show match overview lane",
                    "Render clickable match and bookmark minimap alongside the main scrollbar",
                    toggle_switch("viewer-show-overview", show_overview, t)
                        .debug_selector(|| "settings-viewer-show-overview".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.viewer.show_overview = !this.config.viewer.show_overview;
                            this.emit_change(ConfigSection::Viewer, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Overview lane width",
                    "Width in pixels of the match overview lane (8–64)",
                    self.render_stepper(
                        "viewer-overview-width",
                        FieldKey::OverviewWidth,
                        px(64.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::OverviewWidth,
                                f32::from(dir) * 2.0,
                                8.0..=64.0,
                                0,
                                |c| &mut c.viewer.overview_width,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Line height",
                    "Base log row height in pixels at 100% zoom (16–64)",
                    self.render_stepper(
                        "viewer-line-height",
                        FieldKey::LineHeight,
                        px(64.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::LineHeight,
                                f32::from(dir),
                                16.0..=64.0,
                                0,
                                |c| &mut c.viewer.line_height,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Tab width",
                    "Number of spaces used to expand tab characters (1–16)",
                    self.render_stepper(
                        "viewer-tab-width",
                        FieldKey::TabWidth,
                        px(64.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::TabWidth,
                                isize::from(dir),
                                1..=16,
                                |c| &mut c.viewer.tab_width,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Max display characters",
                    "Per-line render truncation threshold (256–1,000,000)",
                    self.render_stepper(
                        "viewer-max-chars",
                        FieldKey::MaxDisplayChars,
                        px(88.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::MaxDisplayChars,
                                isize::from(dir) * 1000,
                                256..=1_000_000,
                                |c| &mut c.viewer.max_display_chars,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
            ],
        );

        let behavior_card = self.render_card(
            "Behavior & Polling",
            vec![
                self.render_setting_row(
                    "Follow new lines by default",
                    "Automatically enable tail following on newly opened log tabs",
                    toggle_switch("viewer-follow", follow, t)
                        .debug_selector(|| "settings-viewer-follow".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.viewer.follow = !this.config.viewer.follow;
                            this.emit_change(ConfigSection::Viewer, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Include bookmarks in filter pane",
                    "Always display bookmarked lines in the filtered results pane",
                    toggle_switch("viewer-include-bookmarks", include_bookmarks, t)
                        .debug_selector(|| "settings-viewer-include-bookmarks".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.viewer.include_bookmarks =
                                !this.config.viewer.include_bookmarks;
                            this.emit_change(ConfigSection::Viewer, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Copy on select",
                    "Automatically copy inline text selections to the clipboard (excludes line selection)",
                    toggle_switch("viewer-copy-on-select", copy_on_select, t)
                        .debug_selector(|| "settings-viewer-copy-on-select".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.viewer.copy_on_select =
                                !this.config.viewer.copy_on_select;
                            this.emit_change(ConfigSection::Viewer, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Cursor surrounding lines",
                    "Minimum lines kept visible above and below the active line (0–1000)",
                    self.render_stepper(
                        "viewer-surrounding-lines",
                        FieldKey::CursorSurroundingLines,
                        px(64.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::CursorSurroundingLines,
                                isize::from(dir),
                                0..=1000,
                                |c| &mut c.viewer.cursor_surrounding_lines,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "File poll interval (ms)",
                    "How frequently open log files check for appended bytes (100–60,000)",
                    self.render_stepper(
                        "viewer-poll-interval",
                        FieldKey::PollIntervalMs,
                        px(76.0),
                        |this, dir, cx| {
                            this.step_u64(
                                FieldKey::PollIntervalMs,
                                i64::from(dir) * 100,
                                100..=60_000,
                                |c| &mut c.viewer.poll_interval_ms,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
            ],
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_section_header(SettingsSection::Viewer, None, cx))
            .child(display_card)
            .child(behavior_card)
    }

    fn render_search_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let s = &self.config.search;
        let mode = s.mode;
        let case_sensitive = s.case_sensitive;
        let whole_word = s.whole_word;
        let invert = s.invert;
        let highlight_matches = s.highlight_matches;

        let defaults_card = self.render_card(
            "Default Search Options (New Tabs)",
            vec![
                self.render_setting_row(
                    "Default search mode",
                    "Initial query interpretation for newly opened tabs",
                    div()
                        .p_0p5()
                        .rounded_md()
                        .bg(t.elevated)
                        .border_1()
                        .border_color(t.border)
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .child(
                            segmented_button(
                                "search-mode-regex",
                                "Regex",
                                mode == SearchMode::Regex,
                                t,
                            )
                            .debug_selector(|| "settings-search-mode-regex".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.config.search.mode = SearchMode::Regex;
                                this.emit_change(ConfigSection::Search, true, cx);
                                cx.notify();
                            })),
                        )
                        .child(
                            segmented_button(
                                "search-mode-literal",
                                "Literal",
                                mode == SearchMode::Literal,
                                t,
                            )
                            .debug_selector(|| "settings-search-mode-literal".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.config.search.mode = SearchMode::Literal;
                                this.emit_change(ConfigSection::Search, true, cx);
                                cx.notify();
                            })),
                        )
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Match case",
                    "Enable case-sensitive search by default",
                    toggle_switch("search-case", case_sensitive, t)
                        .debug_selector(|| "settings-search-case".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.search.case_sensitive = !this.config.search.case_sensitive;
                            this.emit_change(ConfigSection::Search, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Whole word",
                    "Match whole word boundaries by default",
                    toggle_switch("search-whole-word", whole_word, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.search.whole_word = !this.config.search.whole_word;
                            this.emit_change(ConfigSection::Search, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Exclude matches (invert)",
                    "Show non-matching lines by default",
                    toggle_switch("search-invert", invert, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.search.invert = !this.config.search.invert;
                            this.emit_change(ConfigSection::Search, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Highlight search matches",
                    "Highlight matching text ranges across both panes by default",
                    toggle_switch("search-highlight-matches", highlight_matches, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.search.highlight_matches =
                                !this.config.search.highlight_matches;
                            this.emit_change(ConfigSection::Search, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Context lines",
                    "Lines shown before and after each match in results (0–100)",
                    self.render_stepper(
                        "search-context-lines",
                        FieldKey::ContextLines,
                        px(64.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::ContextLines,
                                isize::from(dir),
                                0..=100,
                                |c| &mut c.search.context_lines,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Max results",
                    "Maximum matching lines collected per search (1–10,000,000)",
                    self.render_stepper(
                        "search-max-results",
                        FieldKey::MaxResults,
                        px(96.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::MaxResults,
                                isize::from(dir) * 10_000,
                                1..=10_000_000,
                                |c| &mut c.search.max_results,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Search history limit",
                    "Maximum past search queries kept in interactive fuzzy history (0–1,000; 0 disables)",
                    self.render_stepper(
                        "search-history-limit",
                        FieldKey::SearchHistoryLimit,
                        px(64.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::SearchHistoryLimit,
                                isize::from(dir),
                                0..=nox::config::MAX_SEARCH_HISTORY_LIMIT,
                                |c| &mut c.search.history_limit,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
            ],
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_section_header(SettingsSection::Search, None, cx))
            .child(defaults_card)
    }

    fn render_patterns_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let preset_count = self.config.search.presets.len();

        let add_preset_btn = self
            .render_primary_action_button(
                "settings-preset-add",
                "settings-preset-add",
                Icon::Plus,
                "Add Preset",
                false,
                cx.listener(|this, _, window, cx| {
                    this.add_preset(window, cx);
                }),
            )
            .into_any_element();

        let table_header = self
            .render_table_header_bar()
            .justify_between()
            .child(div().child("Saved Patterns & Snippets"))
            .child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .child(format!("{preset_count} preset(s)")),
            );

        let mut rows: Vec<AnyElement> = Vec::new();
        if preset_count == 0 {
            rows.push(
                div()
                    .flex_shrink_0()
                    .py_5()
                    .px_4()
                    .text_size(t.small_size)
                    .text_color(t.muted)
                    .child("No saved patterns yet. Click \"Add Preset\" above to create one.")
                    .into_any_element(),
            );
        }

        for (index, preset) in self.config.search.presets.iter().enumerate() {
            let is_snippet = preset.is_snippet();
            let is_regex = preset.mode == SearchMode::Regex;
            let highlight_match = preset.highlight_match;
            let match_case = preset.match_case;
            let whole_word = preset.whole_word;
            let is_first = index == 0;
            let is_last = index + 1 == preset_count;
            let expr_err = self.field_errors.get(&FieldKey::PresetExpr(index)).cloned();
            let warning = preset.select_text_warning();
            let has_select_warning = warning.is_some();
            let hl_tip_theme = t.clone();
            let case_tip_theme = t.clone();
            let word_tip_theme = t.clone();

            rows.push(
                div()
                    .debug_selector(move || format!("settings-preset-row-{index}"))
                    .flex_shrink_0()
                    .px_3p5()
                    .py_2p5()
                    .border_b_1()
                    .border_color(t.border.opacity(0.6))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.render_field_input(
                                ("preset-name", index),
                                format!("settings-preset-name-{index}"),
                                FieldKey::PresetName(index),
                                "Preset name",
                                false,
                                Some(px(136.0)),
                                window,
                                cx,
                            ))
                            .child(
                                div()
                                    .p_0p5()
                                    .rounded_md()
                                    .bg(t.elevated)
                                    .border_1()
                                    .border_color(t.border)
                                    .flex()
                                    .items_center()
                                    .gap_0p5()
                                    .child(
                                        segmented_button(
                                            ("preset-kind-pat", index),
                                            "Pattern",
                                            !is_snippet,
                                            t,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.toggle_preset_kind(index, false, window, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        segmented_button(
                                            ("preset-kind-snip", index),
                                            "Snippet",
                                            is_snippet,
                                            t,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.toggle_preset_kind(index, true, window, cx);
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .p_0p5()
                                    .rounded_md()
                                    .bg(t.elevated)
                                    .border_1()
                                    .border_color(t.border)
                                    .flex()
                                    .items_center()
                                    .gap_0p5()
                                    .child(
                                        segmented_button(
                                            ("preset-mode-re", index),
                                            "Regex",
                                            is_regex,
                                            t,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_preset_mode(index, SearchMode::Regex, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        segmented_button(
                                            ("preset-mode-lit", index),
                                            "Literal",
                                            !is_regex,
                                            t,
                                        )
                                        .debug_selector(move || {
                                            format!("settings-preset-mode-lit-{index}")
                                        })
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_preset_mode(
                                                    index,
                                                    SearchMode::Literal,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ),
                            )
                            .child(div().flex_1())
                            .child(self.render_reorder_delete_buttons(
                                "preset",
                                index,
                                "preset",
                                is_first,
                                is_last,
                                cx.listener(move |this, _, window, cx| {
                                    this.move_preset(index, true, window, cx);
                                }),
                                cx.listener(move |this, _, window, cx| {
                                    this.move_preset(index, false, window, cx);
                                }),
                                cx.listener(move |this, _, window, cx| {
                                    this.delete_preset(index, window, cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(self.render_field_input(
                                ("preset-expr", index),
                                format!("settings-preset-expr-{index}"),
                                FieldKey::PresetExpr(index),
                                if is_snippet {
                                    "Snippet template (e.g. ${1:PID}$0)…"
                                } else {
                                    "Search pattern…"
                                },
                                true,
                                None,
                                window,
                                cx,
                            ))
                            .when(!is_snippet, |el| {
                                el.child(self.render_preset_select_input(
                                    index,
                                    has_select_warning,
                                    window,
                                    cx,
                                ))
                            })
                            .child(
                                div()
                                    .id(("preset-hl", index))
                                    .h(px(26.0))
                                    .px_1p5()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(if highlight_match {
                                        t.accent_border
                                    } else {
                                        t.border
                                    })
                                    .bg(if highlight_match {
                                        t.accent_subtle
                                    } else {
                                        t.elevated
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(Icon::Highlighter.element(
                                        px(13.0),
                                        if highlight_match { t.accent } else { t.muted },
                                    ))
                                    .tooltip_show_delay(TOOLTIP_DELAY)
                                    .tooltip(move |_, cx| {
                                        Tooltip::view(
                                            if highlight_match {
                                                "Highlight match: On"
                                            } else {
                                                "Highlight match: Off"
                                            },
                                            None,
                                            hl_tip_theme.clone(),
                                            cx,
                                        )
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(p) = this.config.search.presets.get_mut(index) {
                                            p.highlight_match = !p.highlight_match;
                                            this.emit_change(ConfigSection::Search, true, cx);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(self.render_tristate_chip(
                                ("preset-case", index),
                                "Aa",
                                match_case,
                                "Match case",
                                case_tip_theme,
                                cx.listener(move |this, _, _, cx| {
                                    this.cycle_preset_toggle(index, true, cx);
                                }),
                            ))
                            .child(self.render_tristate_chip(
                                ("preset-word", index),
                                "W",
                                whole_word,
                                "Whole word",
                                word_tip_theme,
                                cx.listener(move |this, _, _, cx| {
                                    this.cycle_preset_toggle(index, false, cx);
                                }),
                            )),
                    )
                    .when_some(expr_err, |el, msg| {
                        el.child(div().text_size(t.xs_size).text_color(t.danger).child(msg))
                    })
                    .when_some(warning, |el, msg| {
                        el.child(div().text_size(t.xs_size).text_color(t.warning).child(msg))
                    })
                    .into_any_element(),
            );
        }

        let table = self.render_scrollable_table(
            "settings-patterns-table",
            "settings-patterns-rows-scroll",
            "settings-patterns-vscroll",
            false,
            table_header,
            rows,
            cx,
        );

        div()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_section_header(SettingsSection::Patterns, Some(add_preset_btn), cx))
            .child(table)
    }

    fn render_tristate_chip(
        &self,
        id: impl Into<ElementId>,
        badge: &'static str,
        value: PresetToggle,
        label: &'static str,
        tip_theme: Theme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let (suffix, fg, bg, border) = match value {
            PresetToggle::Leave => ("Leave", t.muted, t.elevated, t.border),
            PresetToggle::On => ("On", t.accent, t.accent_subtle, t.accent_border),
            PresetToggle::Off => ("Off", t.warning, t.elevated, t.warning.opacity(0.55)),
        };
        let text = match value {
            PresetToggle::Leave => format!("{badge}·"),
            PresetToggle::On => format!("{badge}+"),
            PresetToggle::Off => format!("{badge}-"),
        };
        let tip = format!("{label}: {suffix} (click to cycle)");
        div()
            .id(id)
            .h(px(26.0))
            .px_1p5()
            .rounded_sm()
            .border_1()
            .border_color(border)
            .bg(bg)
            .font(t.mono_font_spec())
            .text_size(px(10.5))
            .text_color(fg)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(text)
            .tooltip_show_delay(TOOLTIP_DELAY)
            .tooltip(move |_, cx| Tooltip::view(tip.clone(), None, tip_theme.clone(), cx))
            .on_click(on_click)
    }

    fn render_window_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let w = &self.config.window;
        let maximized = w.maximized;
        let show_status_bar = w.show_status_bar;

        let card = self.render_card(
            "Window & Layout",
            vec![
                self.render_setting_row(
                    "Window title",
                    "Title shown in the OS window switcher and titlebar",
                    self.render_field_input(
                        "window-title",
                        "settings-window-title".into(),
                        FieldKey::WindowTitle,
                        "Nox — Log Explorer",
                        false,
                        Some(px(220.0)),
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Show status bar",
                    "Display line telemetry, bookmarks, file size, and zoom badge at the bottom",
                    toggle_switch("window-status-bar", show_status_bar, t)
                        .debug_selector(|| "settings-window-status-bar".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.window.show_status_bar =
                                !this.config.window.show_status_bar;
                            this.emit_change(ConfigSection::Window, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Start maximized",
                    "Open new Nox windows maximized by default",
                    toggle_switch("window-maximized", maximized, t)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.window.maximized = !this.config.window.maximized;
                            this.emit_change(ConfigSection::Window, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Default width",
                    "Initial window width in pixels (640–7680)",
                    self.render_stepper(
                        "window-width",
                        FieldKey::WindowWidth,
                        px(76.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::WindowWidth,
                                f32::from(dir) * 40.0,
                                640.0..=7680.0,
                                0,
                                |c| &mut c.window.width,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Default height",
                    "Initial window height in pixels (480–4320)",
                    self.render_stepper(
                        "window-height",
                        FieldKey::WindowHeight,
                        px(76.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::WindowHeight,
                                f32::from(dir) * 40.0,
                                480.0..=4320.0,
                                0,
                                |c| &mut c.window.height,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Default results height",
                    "Height in pixels of the filtered results pane (100–1200)",
                    self.render_stepper(
                        "window-results-height",
                        FieldKey::ResultsHeight,
                        px(76.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::ResultsHeight,
                                f32::from(dir) * 20.0,
                                100.0..=1200.0,
                                0,
                                |c| &mut c.window.results_height,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Filter resize sensitivity",
                    "Keyboard resize step and hold-glide multiplier (0.1–10.0)",
                    self.render_stepper(
                        "window-resize-sens",
                        FieldKey::FilterResizeSensitivity,
                        px(68.0),
                        |this, dir, cx| {
                            this.step_f32(
                                FieldKey::FilterResizeSensitivity,
                                f32::from(dir) * 0.1,
                                MIN_FILTER_RESIZE_SENSITIVITY..=MAX_FILTER_RESIZE_SENSITIVITY,
                                1,
                                |c| &mut c.window.filter_resize_sensitivity,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
            ],
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_section_header(SettingsSection::Window, None, cx))
            .child(card)
    }

    fn render_files_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let f = &self.config.files;
        let restore_session = f.restore_session;
        let save_session = f.save_session;

        let session_card = self.render_card(
            "Session & History",
            vec![
                self.render_setting_row(
                    "Restore previous session",
                    "Reopen previously active tabs and queries when launched without files",
                    toggle_switch("files-restore-session", restore_session, t)
                        .debug_selector(|| "settings-files-restore-session".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.files.restore_session = !this.config.files.restore_session;
                            this.emit_change(ConfigSection::Files, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Save session on exit",
                    "Persist open tabs, bookmarks, filter height, and zoom level on quit",
                    toggle_switch("files-save-session", save_session, t)
                        .debug_selector(|| "settings-files-save-session".into())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.config.files.save_session = !this.config.files.save_session;
                            this.emit_change(ConfigSection::Files, true, cx);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                self.render_setting_row(
                    "Recent files limit",
                    "Maximum number of recent files remembered (0–1000)",
                    self.render_stepper(
                        "files-recent-limit",
                        FieldKey::RecentLimit,
                        px(68.0),
                        |this, dir, cx| {
                            this.step_usize(
                                FieldKey::RecentLimit,
                                isize::from(dir) * 5,
                                0..=1000,
                                |c| &mut c.files.recent_limit,
                                cx,
                            );
                        },
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
                self.render_setting_row(
                    "Custom session file path",
                    "Leave blank to use the platform default session.json path",
                    self.render_field_input(
                        "files-state-file",
                        "settings-files-state-file".into(),
                        FieldKey::StateFile,
                        "Platform default",
                        true,
                        Some(px(230.0)),
                        window,
                        cx,
                    )
                    .into_any_element(),
                ),
            ],
        );

        let favorites_card = self.render_path_list_card(
            "Favorite Paths",
            "Pinned log files displayed at the top of Recent & favorites.",
            true,
            &self.config.files.favorites,
            window,
            cx,
        );
        let startup_card = self.render_path_list_card(
            "Startup Paths",
            "Log files opened automatically when launched with no CLI arguments.",
            false,
            &self.config.files.startup,
            window,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_section_header(SettingsSection::Files, None, cx))
            .child(session_card)
            .child(favorites_card)
            .child(startup_card)
    }

    fn render_path_list_card(
        &self,
        title: &'static str,
        empty_text: &'static str,
        favorites: bool,
        paths: &[String],
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let kind = if favorites { "fav" } else { "startup" };
        let mut card = div()
            .rounded_lg()
            .border_1()
            .border_color(t.border)
            .bg(t.background)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(34.0))
                    .px_3()
                    .bg(t.elevated)
                    .border_b_1()
                    .border_color(t.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(t.xs_size)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.muted)
                            .child(title),
                    )
                    .child(
                        div()
                            .id(format!("settings-{kind}-add"))
                            .debug_selector(move || format!("settings-{kind}-add"))
                            .h(px(24.0))
                            .px_2()
                            .rounded_sm()
                            .border_1()
                            .border_color(t.border)
                            .bg(t.background)
                            .text_size(t.xs_size)
                            .text_color(t.foreground)
                            .flex()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .hover({
                                let hover = t.hover;
                                move |s| s.bg(hover)
                            })
                            .child(Icon::Plus.element(px(11.0), t.accent))
                            .child("Add path")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.add_file_path_entry(favorites, window, cx);
                            })),
                    ),
            );

        if paths.is_empty() {
            card = card.child(
                div()
                    .px_3()
                    .py_3()
                    .text_size(t.xs_size)
                    .text_color(t.muted)
                    .child(empty_text),
            );
        }

        for index in 0..paths.len() {
            let key = if favorites {
                FieldKey::FavoritePath(index)
            } else {
                FieldKey::StartupPath(index)
            };
            let tip_theme = t.clone();
            card = card.child(
                div()
                    .px_3()
                    .py_2()
                    .when(index + 1 < paths.len(), |el| {
                        el.border_b_1().border_color(t.border.opacity(0.6))
                    })
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        (if favorites {
                            Icon::StarFilled
                        } else {
                            Icon::FileText
                        })
                        .element(ICON_XS, if favorites { t.warning } else { t.muted }),
                    )
                    .child(self.render_field_input(
                        format!("files-{kind}-{index}"),
                        format!("settings-{kind}-path-{index}"),
                        key,
                        "/path/to/app.log",
                        true,
                        None,
                        window,
                        cx,
                    ))
                    .child(self.render_row_action_button(
                        format!("files-{kind}-del-{index}"),
                        format!("settings-{kind}-delete-{index}"),
                        Icon::Trash,
                        "Remove path",
                        false,
                        true,
                        tip_theme,
                        cx.listener(move |this, _, window, cx| {
                            this.delete_file_path_entry(favorites, index, window, cx);
                        }),
                    )),
            );
        }
        card
    }

    fn render_new_binding_dropdown(
        &self,
        kind: NewBindingDropdown,
        draft: &NewBindingDraft,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let t = &self.theme;
        let is_open = draft.open_dropdown == Some(kind);
        let selected_index = kind.selected_index(draft);
        let value_label = kind.option_text(selected_index);

        let trigger_bounds = kind.trigger_bounds(draft);
        let tracked_bounds = trigger_bounds.clone();
        let bounds_tracker = canvas(
            move |bounds, _window, _cx| {
                tracked_bounds.set(bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let trigger = div()
            .id(kind.trigger_id())
            .debug_selector(move || kind.trigger_selector().into())
            .relative()
            .w_full()
            .h(CONTROL_HEIGHT)
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(if is_open { t.accent_border } else { t.border })
            .bg(t.elevated)
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .cursor_pointer()
            .hover({
                let hover = if is_open { t.elevated } else { t.hover };
                move |s| s.bg(hover)
            })
            .child(bounds_tracker)
            .child(
                div()
                    .debug_selector(move || kind.value_selector().into())
                    .flex_1()
                    .min_w_0()
                    .font(t.mono_font_spec())
                    .text_size(t.xs_size)
                    .text_color(t.foreground)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(value_label),
            )
            .child(
                (if is_open {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                })
                .element(px(12.0), if is_open { t.accent } else { t.muted }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_new_binding_dropdown(kind, window, cx);
            }));

        let mut wrapper = div().relative().flex_1().min_w_0().child(trigger);

        if is_open {
            let bounds = trigger_bounds.get();
            let trigger_w = f32::from(bounds.size.width);
            let viewport = window.viewport_size();
            let max_avail_w = if trigger_w > 0.0 {
                (f32::from(viewport.width) - f32::from(bounds.origin.x) - 16.0).max(trigger_w)
            } else {
                kind.min_menu_width()
            };
            let menu_w = trigger_w
                .max(kind.min_menu_width())
                .min(max_avail_w.max(160.0));
            let trigger_bottom = f32::from(bounds.bottom());
            let list_max_h = if trigger_bottom > 0.0 {
                let avail_h = f32::from(viewport.height) - trigger_bottom - 20.0;
                (avail_h - 44.0).clamp(110.0, 260.0)
            } else {
                240.0
            };

            let filter_query = draft.dropdown_filter.read(cx).as_str().to_owned();
            let is_filtering = !filter_query.trim().is_empty();
            let matches = kind.filtered_indices(&filter_query);
            let highlighted = draft
                .dropdown_highlighted
                .min(matches.len().saturating_sub(1));
            let total = kind.total_count();
            let count_badge = if is_filtering {
                format!("{}/{total}", matches.len())
            } else {
                format!("{total}")
            };

            let filter_state = draft.dropdown_filter.clone();
            let filter_focused = filter_state.read(cx).focus_handle(cx).is_focused(window);
            let filter_box = div()
                .h(px(26.0))
                .px_2()
                .rounded_md()
                .bg(t.background)
                .border_1()
                .border_color(if filter_focused {
                    t.accent_border
                } else {
                    t.border
                })
                .flex()
                .items_center()
                .gap_1p5()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_, _, window, cx| {
                        filter_state.read(cx).focus_handle(cx).focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    Icon::Search.element(ICON_XS, if filter_focused { t.accent } else { t.muted }),
                )
                .child(
                    div().flex_1().min_w_0().overflow_hidden().child(
                        self.build_field_text_input(
                            "new-kb-dropdown-filter",
                            "settings-new-kb-dropdown-filter".into(),
                            &draft.dropdown_filter,
                            kind.filter_placeholder(),
                            t.muted,
                            false,
                        )
                        .text_size(t.xs_size),
                    ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font(t.mono_font_spec())
                        .text_size(px(10.0))
                        .text_color(t.muted)
                        .child(count_badge),
                )
                .when(!filter_query.is_empty(), |el| {
                    let hover_bg = t.hover;
                    el.child(
                        div()
                            .id("new-kb-dropdown-filter-clear")
                            .debug_selector(|| "settings-new-kb-dropdown-filter-clear".into())
                            .size(px(18.0))
                            .flex_shrink_0()
                            .rounded_sm()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .child(Icon::Close.element(px(11.0), t.muted))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(draft) = &mut this.new_binding {
                                    Self::clear_new_binding_dropdown_filter(draft, cx);
                                    let selected = kind.selected_index(draft);
                                    draft.dropdown_highlighted = selected;
                                    draft.dropdown_scroll.set_offset(point(px(0.), px(0.)));
                                    draft.dropdown_scroll.scroll_to_item(selected);
                                    draft
                                        .dropdown_filter
                                        .read(cx)
                                        .focus_handle(cx)
                                        .focus(window, cx);
                                    cx.notify();
                                }
                            })),
                    )
                });

            let mut list = div()
                .id(kind.list_id())
                .debug_selector(move || kind.list_selector().into())
                .max_h(px(list_max_h))
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&draft.dropdown_scroll)
                .flex()
                .flex_col()
                .gap_0p5();

            if matches.is_empty() {
                list = list.child(
                    div()
                        .debug_selector(|| "settings-new-kb-dropdown-empty".into())
                        .px_2()
                        .py_3()
                        .text_size(t.xs_size)
                        .text_color(t.muted)
                        .child(kind.empty_label()),
                );
            } else {
                let id_prefix = kind.option_id_prefix();
                let selector_prefix = kind.option_selector_prefix();
                for (row_index, option_index) in matches.into_iter().enumerate() {
                    let is_selected = option_index == selected_index;
                    let is_highlighted = row_index == highlighted;
                    let hover_bg = t.hover;
                    let label_el = div()
                        .flex_1()
                        .min_w_0()
                        .font(t.mono_font_spec())
                        .text_size(t.xs_size)
                        .font_weight(if is_selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if is_selected { t.accent } else { t.foreground })
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(kind.option_text(option_index));

                    list = list.child(
                        div()
                            .id((id_prefix, option_index))
                            .debug_selector(move || format!("{selector_prefix}-{option_index}"))
                            .w_full()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(if is_highlighted {
                                t.accent_border
                            } else {
                                gpui::transparent_black()
                            })
                            .bg(if is_highlighted {
                                t.selection
                            } else if is_selected {
                                t.accent_subtle.opacity(0.5)
                            } else {
                                gpui::transparent_black()
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .cursor_pointer()
                            .hover(move |s| if is_highlighted { s } else { s.bg(hover_bg) })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                if let Some(draft) = &mut this.new_binding
                                    && draft.dropdown_highlighted != row_index
                                {
                                    draft.dropdown_highlighted = row_index;
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_new_binding_dropdown_option(
                                    kind,
                                    option_index,
                                    window,
                                    cx,
                                );
                            }))
                            .child(label_el)
                            .when(is_selected, |el| {
                                el.child(Icon::Check.element(px(12.0), t.accent))
                            }),
                    );
                }
            }

            let out_trigger_bounds = trigger_bounds;
            let menu = div()
                .id(kind.menu_id())
                .debug_selector(move || kind.menu_selector().into())
                .occlude()
                .absolute()
                .left_0()
                .top(CONTROL_HEIGHT + px(4.0))
                .w(px(menu_w))
                .p_1p5()
                .rounded_lg()
                .bg(t.elevated)
                .border_1()
                .border_color(t.border)
                .shadow_lg()
                .flex()
                .flex_col()
                .gap_1()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if !out_trigger_bounds.get().contains(&event.position) {
                        this.dismiss_new_binding_dropdown(cx);
                    }
                }))
                .capture_action(cx.listener(|this, _: &input_actions::NavDown, _, cx| {
                    cx.stop_propagation();
                    this.move_new_binding_dropdown_highlight(1, cx);
                }))
                .capture_action(cx.listener(|this, _: &input_actions::NavUp, _, cx| {
                    cx.stop_propagation();
                    this.move_new_binding_dropdown_highlight(-1, cx);
                }))
                .on_action(cx.listener(|this, _: &input_actions::Enter, window, cx| {
                    this.confirm_highlighted_dropdown_option(window, cx);
                }))
                .child(filter_box)
                .child(list);

            wrapper = wrapper.child(deferred(menu).priority(1));
        }

        wrapper
    }

    fn render_keyboard_section(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let query = self
            .keyboard_filter
            .read(cx)
            .as_str()
            .trim()
            .to_ascii_lowercase();
        let total = self.config.keyboard.bindings.len();

        let filtered: Vec<(usize, &Binding)> = self
            .config
            .keyboard
            .bindings
            .iter()
            .enumerate()
            .filter(|(_, binding)| {
                if query.is_empty() {
                    return true;
                }
                binding.keys.to_ascii_lowercase().contains(&query)
                    || binding.action.as_str().contains(&query)
                    || binding
                        .context
                        .as_str()
                        .to_ascii_lowercase()
                        .contains(&query)
                    || format_shortcut(&binding.keys)
                        .to_ascii_lowercase()
                        .contains(&query)
            })
            .collect();

        let add_btn = self
            .render_primary_action_button(
                "settings-kb-add",
                "settings-kb-add",
                Icon::Plus,
                "Add Binding",
                self.new_binding.is_some(),
                cx.listener(|this, _, window, cx| {
                    this.open_new_binding_form(window, cx);
                }),
            )
            .into_any_element();

        let filter_focused = self
            .keyboard_filter
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let filter_bar =
            div()
                .debug_selector(|| "settings-kb-filter-bar".into())
                .flex_shrink_0()
                .h(px(32.0))
                .px_2p5()
                .rounded_md()
                .bg(t.background)
                .border_1()
                .border_color(if filter_focused {
                    t.accent_border
                } else {
                    t.border
                })
                .flex()
                .items_center()
                .gap_2()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.keyboard_filter
                            .read(cx)
                            .focus_handle(cx)
                            .focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    Icon::Search.element(ICON_XS, if filter_focused { t.accent } else { t.muted }),
                )
                .child(div().flex_1().min_w_0().overflow_hidden().child(
                    self.build_field_text_input(
                        "settings-kb-filter",
                        "settings-kb-filter".into(),
                        &self.keyboard_filter,
                        "Filter shortcuts by action, key, or context…",
                        t.muted,
                        false,
                    ),
                ))
                .child(
                    div()
                        .font(t.mono_font_spec())
                        .text_size(t.xs_size)
                        .text_color(t.muted)
                        .child(if query.is_empty() {
                            format!("{total}")
                        } else {
                            format!("{}/{total}", filtered.len())
                        }),
                );

        let new_binding_card = self.new_binding.as_ref().map(|draft| {
            let keys_state = draft.keys.clone();
            let keys_focused = keys_state.read(cx).focus_handle(cx).is_focused(window);
            let error = draft.error.clone();

            let left_content = div()
                .debug_selector(|| "settings-kb-new-left".into())
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .debug_selector(|| "settings-kb-new-title".into())
                        .text_size(t.xs_size)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.accent)
                        .child("New Keybinding"),
                )
                .child(
                    div()
                        .debug_selector(|| "settings-kb-new-controls".into())
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(self.render_new_binding_dropdown(
                            NewBindingDropdown::Action,
                            draft,
                            window,
                            cx,
                        ))
                        .child(self.render_new_binding_dropdown(
                            NewBindingDropdown::Context,
                            draft,
                            window,
                            cx,
                        ))
                        .child(
                            div().flex_1().min_w_0().child(
                                div()
                                    .debug_selector(|| "settings-new-kb-keys-box".into())
                                    .w_full()
                                    .h(CONTROL_HEIGHT)
                                    .px_2()
                                    .rounded_md()
                                    .bg(t.background)
                                    .border_1()
                                    .border_color(if keys_focused {
                                        t.accent_border
                                    } else {
                                        t.border
                                    })
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            this.dismiss_new_binding_dropdown(cx);
                                            keys_state.read(cx).focus_handle(cx).focus(window, cx);
                                            cx.stop_propagation();
                                        }),
                                    )
                                    .on_action(cx.listener(
                                        |this, _: &input_actions::Enter, window, cx| {
                                            this.commit_new_binding(window, cx);
                                        },
                                    ))
                                    .child(self.build_field_text_input(
                                        "new-kb-keys",
                                        "settings-new-kb-keys".into(),
                                        &draft.keys,
                                        "e.g. secondary-k",
                                        t.muted,
                                        true,
                                    )),
                            ),
                        ),
                )
                .when_some(error, |el, msg| {
                    el.child(div().text_size(t.xs_size).text_color(t.danger).child(msg))
                });

            let action_buttons = div()
                .debug_selector(|| "settings-kb-new-actions".into())
                .w(px(80.0))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .id("new-kb-save")
                        .debug_selector(|| "settings-new-kb-save".into())
                        .flex_1()
                        .w_full()
                        .min_h(px(26.0))
                        .px_3()
                        .rounded_md()
                        .border_1()
                        .border_color(t.accent)
                        .bg(t.accent)
                        .text_color(t.on_accent)
                        .text_size(t.xs_size)
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover({
                            let bg = t.accent.opacity(0.88);
                            move |s| s.bg(bg)
                        })
                        .child("Add")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.commit_new_binding(window, cx);
                        })),
                )
                .child(
                    div()
                        .id("new-kb-cancel")
                        .debug_selector(|| "settings-new-kb-cancel".into())
                        .flex_1()
                        .w_full()
                        .min_h(px(26.0))
                        .px_3()
                        .rounded_md()
                        .border_1()
                        .border_color(t.border)
                        .bg(t.elevated)
                        .text_color(t.foreground)
                        .text_size(t.xs_size)
                        .font_weight(FontWeight::MEDIUM)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover({
                            let hover = t.hover;
                            move |s| s.bg(hover)
                        })
                        .child("Cancel")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cancel_new_binding(window, cx);
                        })),
                );

            div()
                .debug_selector(|| "settings-kb-new-card".into())
                .flex_shrink_0()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(t.accent_border)
                .bg(t.background)
                .flex()
                .flex_row()
                .gap_3()
                .child(left_content)
                .child(action_buttons)
        });

        let table_header = self
            .render_table_header_bar()
            .gap_2()
            .child(div().flex_1().min_w_0().child("Action"))
            .child(div().w(px(164.0)).flex_shrink_0().child("Context"))
            .child(div().w(px(168.0)).flex_shrink_0().child("Key Sequence"))
            .child(div().w(ROW_ACTIONS_COL_WIDTH).flex_shrink_0());

        let mut rows: Vec<AnyElement> = Vec::new();
        if filtered.is_empty() {
            rows.push(
                div()
                    .flex_shrink_0()
                    .py_5()
                    .px_4()
                    .text_size(t.small_size)
                    .text_color(t.muted)
                    .child("No matching keyboard shortcuts.")
                    .into_any_element(),
            );
        }

        for (pos, &(index, binding)) in filtered.iter().enumerate() {
            let prev_index = pos.checked_sub(1).map(|p| filtered[p].0);
            let next_index = filtered.get(pos + 1).map(|&(i, _)| i);
            let err = self
                .field_errors
                .get(&FieldKey::BindingKeys(index))
                .cloned();
            rows.push(
                div()
                    .debug_selector(move || format!("settings-kb-row-{index}"))
                    .flex_shrink_0()
                    .px_3p5()
                    .py_1p5()
                    .border_b_1()
                    .border_color(t.border.opacity(0.6))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .debug_selector(move || format!("settings-kb-action-{index}"))
                                    .flex_1()
                                    .min_w_0()
                                    .font(t.mono_font_spec())
                                    .text_size(t.small_size)
                                    .text_color(t.foreground)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(binding.action.as_str()),
                            )
                            .child(
                                div().w(px(164.0)).flex_shrink_0().child(
                                    div()
                                        .debug_selector(move || {
                                            format!("settings-kb-context-{index}")
                                        })
                                        .h(CONTROL_HEIGHT)
                                        .px_2()
                                        .rounded_md()
                                        .bg(t.elevated)
                                        .border_1()
                                        .border_color(t.border)
                                        .flex()
                                        .items_center()
                                        .font(t.mono_font_spec())
                                        .text_size(t.xs_size)
                                        .text_color(t.muted)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(binding.context.as_str()),
                                ),
                            )
                            .child(self.render_field_input(
                                ("kb-keys", index),
                                format!("settings-kb-keys-{index}"),
                                FieldKey::BindingKeys(index),
                                "secondary-…",
                                true,
                                Some(px(168.0)),
                                window,
                                cx,
                            ))
                            .child(
                                self.render_reorder_delete_buttons(
                                    "kb",
                                    index,
                                    "binding",
                                    prev_index.is_none(),
                                    next_index.is_none(),
                                    cx.listener(move |this, _, window, cx| {
                                        if let Some(target) = prev_index {
                                            this.move_binding(index, target, window, cx);
                                        }
                                    }),
                                    cx.listener(move |this, _, window, cx| {
                                        if let Some(target) = next_index {
                                            this.move_binding(index, target, window, cx);
                                        }
                                    }),
                                    cx.listener(move |this, _, window, cx| {
                                        this.delete_binding(index, window, cx);
                                    }),
                                )
                                .w(ROW_ACTIONS_COL_WIDTH)
                                .flex_shrink_0()
                                .justify_end(),
                            ),
                    )
                    .when_some(err, |el, msg| {
                        el.child(div().text_size(t.xs_size).text_color(t.danger).child(msg))
                    })
                    .into_any_element(),
            );
        }

        let table = self.render_scrollable_table(
            "settings-kb-table",
            "settings-kb-rows-scroll",
            "settings-kb-vscroll",
            false,
            table_header,
            rows,
            cx,
        );

        div()
            .h_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_section_header(SettingsSection::Keyboard, Some(add_btn), cx))
            .child(filter_bar)
            .when_some(new_binding_card, |el, card| el.child(card))
            .child(table)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_reorder_delete_buttons(
        &self,
        prefix: &'static str,
        index: usize,
        item_label: &'static str,
        up_disabled: bool,
        down_disabled: bool,
        on_up: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_down: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_delete: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap_0p5()
            .child(self.render_row_action_button(
                (SharedString::from(format!("{prefix}-up")), index),
                format!("settings-{prefix}-up-{index}"),
                Icon::ChevronUp,
                format!("Move {item_label} up"),
                up_disabled,
                false,
                self.theme.clone(),
                on_up,
            ))
            .child(self.render_row_action_button(
                (SharedString::from(format!("{prefix}-down")), index),
                format!("settings-{prefix}-down-{index}"),
                Icon::ChevronDown,
                format!("Move {item_label} down"),
                down_disabled,
                false,
                self.theme.clone(),
                on_down,
            ))
            .child(self.render_row_action_button(
                (SharedString::from(format!("{prefix}-del")), index),
                format!("settings-{prefix}-delete-{index}"),
                Icon::Trash,
                format!("Delete {item_label}"),
                false,
                true,
                self.theme.clone(),
                on_delete,
            ))
    }

    #[allow(clippy::too_many_arguments)]
    fn render_row_action_button(
        &self,
        id: impl Into<ElementId>,
        selector: String,
        icon: Icon,
        tooltip: impl Into<SharedString>,
        disabled: bool,
        danger: bool,
        tip_theme: Theme,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let t = &self.theme;
        let tooltip = tooltip.into();
        let fg = if disabled {
            t.muted.opacity(0.3)
        } else {
            t.muted
        };
        let hover_bg = if danger { t.danger_subtle } else { t.hover };
        let hover_fg = if danger { t.danger } else { t.foreground };
        let group_name = SharedString::from(selector.clone());

        let mut btn = div()
            .id(id)
            .group(group_name.clone())
            .debug_selector(move || selector.clone())
            .size(px(24.0))
            .flex_shrink_0()
            .rounded_sm()
            .flex()
            .items_center()
            .justify_center()
            .child(icon.element(px(13.0), fg).when(!disabled, |el| {
                el.group_hover(group_name, move |s| s.text_color(hover_fg))
            }))
            .tooltip_show_delay(TOOLTIP_DELAY)
            .tooltip(move |_, cx| Tooltip::view(tooltip.clone(), None, tip_theme.clone(), cx));

        if !disabled {
            btn = btn
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(on_click);
        }
        btn
    }
}

impl Render for SettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let uses_fixed_table = self.active_section.uses_fixed_table_layout();

        let content = match self.active_section {
            SettingsSection::Appearance => self.render_appearance_section(window, cx),
            SettingsSection::Viewer => self.render_viewer_section(window, cx),
            SettingsSection::Search => self.render_search_section(window, cx),
            SettingsSection::Patterns => self.render_patterns_section(window, cx),
            SettingsSection::Highlighting => self.render_highlighting_section(window, cx),
            SettingsSection::Window => self.render_window_section(window, cx),
            SettingsSection::Files => self.render_files_section(window, cx),
            SettingsSection::Keyboard => self.render_keyboard_section(window, cx),
        };

        let content_pane = if uses_fixed_table {
            div()
                .debug_selector(|| "settings-content".into())
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .px_5()
                .py_4()
                .child(content)
                .into_any_element()
        } else {
            div()
                .id("settings-content-scroll")
                .debug_selector(|| "settings-content".into())
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&self.content_scroll)
                .px_5()
                .py_4()
                .child(content)
                .into_any_element()
        };

        div()
            .id("settings-modal")
            .debug_selector(|| "settings-modal".into())
            .key_context("Workspace Settings")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(t.panel)
            .font(t.ui_font_spec())
            .text_size(t.ui_size)
            .text_color(t.foreground)
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, action: &Execute, window, cx| {
                this.handle_action(action.command, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if this.focused_text_input(window, cx).is_none() {
                        this.focus_handle.focus(window, cx);
                    }
                }),
            )
            .on_mouse_move_all({
                let view = cx.entity().downgrade();
                move |event: &MouseMoveEvent, phase, _hitbox, _window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let _ = view.update(cx, |this, cx| {
                            this.handle_table_scrollbar_drag_move(event, cx);
                        });
                    }
                }
            })
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.table_scrollbar_drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.table_scrollbar_drag.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .child(self.render_header(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(self.render_sidebar(cx))
                    .child(content_pane),
            )
    }
}

fn format_float(value: f32) -> String {
    if (value - value.round()).abs() < 1e-4 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.1}")
    }
}

fn compact_path_display(path: &std::path::Path) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home_path = std::path::Path::new(&home);
        if let Ok(rest) = path.strip_prefix(home_path) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

fn parse_f32_range(raw: &str, min: f32, max: f32, label: &str) -> Result<f32, String> {
    let val = raw
        .parse::<f32>()
        .map_err(|_| format!("{label} must be a number"))?;
    if !val.is_finite() || !(min..=max).contains(&val) {
        return Err(format!("{label} must be {min}–{max}"));
    }
    Ok(val)
}

fn parse_usize_range(raw: &str, min: usize, max: usize, label: &str) -> Result<usize, String> {
    let val = raw
        .parse::<usize>()
        .map_err(|_| format!("{label} must be a whole number"))?;
    if !(min..=max).contains(&val) {
        return Err(format!("{label} must be {min}–{max}"));
    }
    Ok(val)
}

fn parse_u64_range(raw: &str, min: u64, max: u64, label: &str) -> Result<u64, String> {
    let val = raw
        .parse::<u64>()
        .map_err(|_| format!("{label} must be a whole number"))?;
    if !(min..=max).contains(&val) {
        return Err(format!("{label} must be {min}–{max}"));
    }
    Ok(val)
}

fn validate_preset(preset: &Preset) -> Result<(), String> {
    match (&preset.pattern, &preset.snippet) {
        (Some(pattern), None) => {
            if preset.mode == SearchMode::Regex {
                let compiled = if preset.whole_word == PresetToggle::On {
                    format!(r"\b(?:{pattern})\b")
                } else {
                    pattern.clone()
                };
                regex::RegexBuilder::new(&compiled)
                    .case_insensitive(preset.match_case == PresetToggle::Off)
                    .build()
                    .map_err(|err| format!("Invalid regex: {err}"))?;
            }
            Ok(())
        }
        (None, Some(snippet)) => {
            let parsed =
                ParsedSnippet::parse(snippet).map_err(|err| format!("Invalid snippet: {err}"))?;
            if preset.mode == SearchMode::Regex {
                let expanded = parsed.validation_regex_text();
                let compiled = if preset.whole_word == PresetToggle::On {
                    format!(r"\b(?:{expanded})\b")
                } else {
                    expanded
                };
                regex::RegexBuilder::new(&compiled)
                    .case_insensitive(preset.match_case == PresetToggle::Off)
                    .build()
                    .map_err(|err| format!("Invalid regex: {err}"))?;
            }
            Ok(())
        }
        _ => Err("Preset must define either pattern or snippet".to_owned()),
    }
}
