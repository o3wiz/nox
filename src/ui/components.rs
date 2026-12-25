use super::{
    icons::Icon,
    theme::{ICON_SM, Theme},
};
use gpui::{prelude::*, *};
use std::time::Duration;

pub const TOOLTIP_DELAY: Duration = Duration::from_millis(220);

/// Standard height for single-line settings inputs, badges, and swatch buttons.
pub const CONTROL_HEIGHT: Pixels = px(28.0);

/// Width of the embedded up/down spinbutton column inside a numeric input field.
pub const NUMBER_SPINNER_WIDTH: Pixels = px(22.0);

/// Floating tooltip pairing a concise action label with an optional keyboard shortcut keycap.
pub struct Tooltip {
    label: SharedString,
    shortcut: Option<SharedString>,
    theme: Theme,
}

impl Tooltip {
    pub fn view(
        label: impl Into<SharedString>,
        shortcut: Option<SharedString>,
        theme: Theme,
        cx: &mut App,
    ) -> AnyView {
        let label = label.into();
        cx.new(move |_| Self {
            label,
            shortcut,
            theme,
        })
        .into()
    }
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        div()
            .pl_2()
            .pr_2()
            .py_1()
            .rounded_md()
            .bg(t.elevated)
            .border_1()
            .border_color(t.border)
            .shadow_md()
            .font(t.ui_font_spec())
            .text_size(t.small_size)
            .text_color(t.foreground)
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .child(self.label.clone())
            .when_some(self.shortcut.clone(), |el, key| {
                el.child(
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
                        .child(key),
                )
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Ghost,
    Active,
    Primary,
    Subtle,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct IconButtonStyle {
    bg: Hsla,
    border: Hsla,
    fg: Hsla,
    hover_bg: Hsla,
    hover_fg: Hsla,
    opacity: Option<f32>,
    interactive: bool,
}

fn icon_button_style(tone: ButtonTone, theme: &Theme) -> IconButtonStyle {
    match tone {
        ButtonTone::Ghost => IconButtonStyle {
            bg: gpui::transparent_black(),
            border: gpui::transparent_black(),
            fg: theme.muted,
            hover_bg: theme.hover,
            hover_fg: theme.foreground,
            opacity: None,
            interactive: true,
        },
        ButtonTone::Subtle => IconButtonStyle {
            bg: theme.elevated,
            border: theme.border,
            fg: theme.foreground,
            hover_bg: theme.hover,
            hover_fg: theme.foreground,
            opacity: None,
            interactive: true,
        },
        ButtonTone::Active => IconButtonStyle {
            bg: theme.accent_subtle,
            border: theme.accent_border,
            fg: theme.accent,
            hover_bg: theme.accent_subtle,
            hover_fg: theme.accent,
            opacity: None,
            interactive: true,
        },
        ButtonTone::Primary => IconButtonStyle {
            bg: theme.accent,
            border: theme.accent,
            fg: theme.on_accent,
            hover_bg: theme.accent.opacity(0.88),
            hover_fg: theme.on_accent,
            opacity: None,
            interactive: true,
        },
        ButtonTone::Disabled => IconButtonStyle {
            bg: theme.elevated,
            border: theme.border,
            fg: theme.muted,
            hover_bg: theme.elevated,
            hover_fg: theme.muted,
            opacity: Some(0.6),
            interactive: false,
        },
    }
}

/// Crisp icon-only button with stable bounds, semantic state styling, and rich tooltip.
pub fn icon_button(
    id: &'static str,
    icon: Icon,
    tooltip: impl Into<SharedString>,
    shortcut: Option<SharedString>,
    tone: ButtonTone,
    theme: &Theme,
) -> Stateful<Div> {
    let tooltip: SharedString = tooltip.into();
    let tip_theme = theme.clone();
    let style = icon_button_style(tone, theme);

    div()
        .id(id)
        .group(id)
        .size(px(32.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(style.border)
        .bg(style.bg)
        .when_some(style.opacity, |el, opacity| el.opacity(opacity))
        .when(style.interactive, |el| {
            el.cursor_pointer().hover(move |s| s.bg(style.hover_bg))
        })
        .child(
            icon.element(ICON_SM, style.fg)
                .when(style.interactive, |el| {
                    el.group_hover(id, move |s| s.text_color(style.hover_fg))
                }),
        )
        .when(!tooltip.is_empty(), |el| {
            el.tooltip_show_delay(TOOLTIP_DELAY)
                .tooltip(move |_window, cx| {
                    Tooltip::view(tooltip.clone(), shortcut.clone(), tip_theme.clone(), cx)
                })
        })
}

/// Compact 26x26 toggle icon button designed to live inline inside the search bar.
pub fn search_toggle(
    id: &'static str,
    icon: Icon,
    tooltip: impl Into<SharedString>,
    shortcut: Option<SharedString>,
    enabled: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let tooltip: SharedString = tooltip.into();
    let tip_theme = theme.clone();
    let (bg, border, fg, hover_bg, hover_fg) = if enabled {
        (
            theme.accent_subtle,
            theme.accent_border,
            theme.accent,
            theme.accent_subtle,
            theme.accent,
        )
    } else {
        (
            gpui::transparent_black(),
            gpui::transparent_black(),
            theme.muted,
            theme.hover,
            theme.foreground,
        )
    };

    div()
        .id(id)
        .group(id)
        .size(px(26.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_1()
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(
            icon.element(px(14.0), fg)
                .group_hover(id, move |s| s.text_color(hover_fg)),
        )
        .when(!tooltip.is_empty(), |el| {
            el.tooltip_show_delay(TOOLTIP_DELAY)
                .tooltip(move |_window, cx| {
                    Tooltip::view(tooltip.clone(), shortcut.clone(), tip_theme.clone(), cx)
                })
        })
}

/// Vertical hairline separator between logical groups of toolbar icons.
pub fn toolbar_divider(theme: &Theme) -> Div {
    div()
        .w(px(1.0))
        .h(px(18.0))
        .mx_1()
        .flex_shrink_0()
        .bg(theme.border)
}

/// Standard Windows 10/11 caption button width (matches WinUI / DWM metrics).
const WINDOWS_CAPTION_BUTTON_WIDTH: Pixels = px(46.0);

/// Returns whether custom Windows minimize/maximize/close controls should be
/// rendered in transparent-titlebar headers.
pub fn should_show_windows_window_controls(window: &Window) -> bool {
    cfg!(target_os = "windows") && !window.is_fullscreen()
}

/// Native-style Windows minimize, maximize/restore, and close controls for
/// custom titlebars (`TitlebarOptions { appears_transparent: true, .. }`).
///
/// Mirrors Zed's `WindowsWindowControls`: each button sets `.occlude()` and a
/// `WindowControlArea` (`Min`, `Max`, `Close`) without stopping mouse
/// propagation so GPUI's Windows backend handles `WM_NCHITTEST` (`HTMINBUTTON`,
/// `HTMAXBUTTON`, `HTCLOSE`), native minimize/maximize/close actions, and
/// Windows 11 Snap Layouts.
#[derive(IntoElement)]
pub struct WindowsWindowControls {
    caption_font: Option<SharedString>,
    foreground: Hsla,
    muted: Hsla,
    hover: Hsla,
}

impl WindowsWindowControls {
    pub fn new(theme: &Theme) -> Self {
        Self {
            caption_font: theme.windows_caption_font.clone(),
            foreground: theme.foreground,
            muted: theme.muted,
            hover: theme.hover,
        }
    }
}

impl RenderOnce for WindowsWindowControls {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let style = WindowsCaptionStyle {
            caption_font: self.caption_font.clone(),
            foreground: self.foreground,
            muted: self.muted,
            hover: self.hover,
        };
        let maximize_kind = if window.is_maximized() {
            WindowsCaptionButtonKind::Restore
        } else {
            WindowsCaptionButtonKind::Maximize
        };

        div()
            .id("windows-window-controls")
            .debug_selector(|| "windows-window-controls".into())
            .flex()
            .flex_row()
            .items_stretch()
            .self_stretch()
            .h_full()
            .flex_shrink_0()
            .when_some(self.caption_font, |el, font_name| el.font_family(font_name))
            .child(WindowsCaptionButton {
                kind: WindowsCaptionButtonKind::Minimize,
                style: style.clone(),
            })
            .child(WindowsCaptionButton {
                kind: maximize_kind,
                style: style.clone(),
            })
            .child(WindowsCaptionButton {
                kind: WindowsCaptionButtonKind::Close,
                style,
            })
    }
}

#[derive(Clone)]
struct WindowsCaptionStyle {
    caption_font: Option<SharedString>,
    foreground: Hsla,
    muted: Hsla,
    hover: Hsla,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowsCaptionButtonKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl WindowsCaptionButtonKind {
    #[inline]
    fn id(self) -> &'static str {
        match self {
            Self::Minimize => "window-minimize",
            Self::Maximize => "window-maximize",
            Self::Restore => "window-restore",
            Self::Close => "window-close",
        }
    }

    /// Segoe Fluent Icons (Windows 11) / Segoe MDL2 Assets (Windows 10) code points.
    #[inline]
    fn glyph(self) -> &'static str {
        match self {
            Self::Minimize => "\u{e921}",
            Self::Maximize => "\u{e922}",
            Self::Restore => "\u{e923}",
            Self::Close => "\u{e8bb}",
        }
    }

    #[inline]
    fn fallback_icon(self) -> Icon {
        match self {
            Self::Minimize => Icon::WindowMinimize,
            Self::Maximize => Icon::WindowMaximize,
            Self::Restore => Icon::WindowRestore,
            Self::Close => Icon::WindowClose,
        }
    }

    #[inline]
    fn control_area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Maximize | Self::Restore => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }
}

#[derive(IntoElement)]
struct WindowsCaptionButton {
    kind: WindowsCaptionButtonKind,
    style: WindowsCaptionStyle,
}

impl RenderOnce for WindowsCaptionButton {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let enabled = match self.kind {
            WindowsCaptionButtonKind::Minimize => window.is_minimizable(),
            WindowsCaptionButtonKind::Maximize | WindowsCaptionButtonKind::Restore => {
                window.is_resizable()
            }
            WindowsCaptionButtonKind::Close => true,
        };
        let fg = if !enabled {
            self.style.muted.opacity(0.4)
        } else if window.is_window_active() {
            self.style.foreground
        } else {
            self.style.muted
        };
        let (hover_bg, hover_fg, active_bg, active_fg) = match self.kind {
            WindowsCaptionButtonKind::Close => {
                let close_red = rgb_to_hsla(rgb(0xE81123));
                (
                    close_red,
                    gpui::white(),
                    close_red.opacity(0.8),
                    gpui::white().opacity(0.8),
                )
            }
            _ => (
                self.style.hover,
                self.style.foreground,
                self.style.hover.opacity(0.7),
                self.style.foreground.opacity(0.85),
            ),
        };
        let id = self.kind.id();
        let has_font = self.style.caption_font.is_some();

        div()
            .id(id)
            .group(id)
            .debug_selector(move || id.into())
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .w(WINDOWS_CAPTION_BUTTON_WIDTH)
            .h_full()
            .text_size(px(10.0))
            .text_color(fg)
            .when(enabled, |style| {
                style
                    .hover(move |style| style.bg(hover_bg).text_color(hover_fg))
                    .active(move |style| style.bg(active_bg).text_color(active_fg))
            })
            .window_control_area(self.kind.control_area())
            .child(if has_font {
                self.kind.glyph().into_any_element()
            } else {
                let icon = self.kind.fallback_icon().element(px(12.0), fg);
                if enabled {
                    icon.group_hover(id, move |style| style.text_color(hover_fg))
                        .into_any_element()
                } else {
                    icon.into_any_element()
                }
            })
    }
}

/// Compact pill toggle switch for boolean settings.
pub fn toggle_switch(id: impl Into<ElementId>, checked: bool, theme: &Theme) -> Stateful<Div> {
    let track_bg = if checked {
        theme.accent
    } else {
        theme.elevated
    };
    let track_border = if checked { theme.accent } else { theme.border };
    let thumb_bg = if checked {
        theme.on_accent
    } else {
        theme.muted
    };
    let hover_border = if checked {
        theme.accent
    } else {
        theme.accent_border
    };

    div()
        .id(id)
        .w(px(34.0))
        .h(px(18.0))
        .px(px(2.0))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(track_border)
        .bg(track_bg)
        .flex()
        .items_center()
        .when(checked, |el| el.justify_end())
        .when(!checked, |el| el.justify_start())
        .cursor_pointer()
        .hover(move |s| s.border_color(hover_border))
        .child(div().size(px(12.0)).rounded_full().bg(thumb_bg))
}

/// Compact pill button for segmented controls (e.g. `Regex` / `Literal`).
pub fn segmented_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let (bg, border, fg, hover_bg) = if active {
        (
            theme.accent_subtle,
            theme.accent_border,
            theme.accent,
            theme.accent_subtle,
        )
    } else {
        (
            gpui::transparent_black(),
            gpui::transparent_black(),
            theme.muted,
            theme.hover,
        )
    };
    let hover_fg = if active {
        theme.accent
    } else {
        theme.foreground
    };

    div()
        .id(id)
        .h(px(24.0))
        .px_2()
        .rounded_sm()
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(theme.xs_size)
        .font_weight(if active {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(fg)
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .child(label.into())
}

/// Solid full-bleed color swatch button used in Highlighting rows and Appearance color grids.
pub fn color_swatch_badge(
    id: impl Into<ElementId>,
    color_hex: &str,
    active: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let parsed = nox::config::color(color_hex)
        .map(|hex| rgb_to_hsla(rgb(hex)))
        .unwrap_or(theme.danger);
    let border = if active {
        theme.foreground
    } else {
        theme.border
    };
    let hover_border = theme.foreground;

    div()
        .id(id)
        .size(CONTROL_HEIGHT)
        .flex_shrink_0()
        .rounded_md()
        .when(active, |el| el.border_2())
        .when(!active, |el| el.border_1())
        .border_color(border)
        .bg(parsed)
        .cursor_pointer()
        .hover(move |s| s.border_color(hover_border))
}

fn number_spinner_button(
    id: SharedString,
    selector: String,
    icon: Icon,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover_bg = theme.hover;
    let active_bg = theme.selection;
    let hover_fg = theme.foreground;

    div()
        .id(id.clone())
        .group(id.clone())
        .debug_selector(move || selector.clone())
        .flex_1()
        .w_full()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(active_bg))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_click)
        .child(
            icon.element(px(11.0), theme.muted)
                .group_hover(id, move |s| s.text_color(hover_fg)),
        )
}

/// Embedded HTML-style vertical up/down spinbutton column for numeric input fields.
pub fn number_input_spinner(
    id_prefix: &str,
    selector_prefix: &str,
    theme: &Theme,
    on_inc: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_dec: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let spinner_selector = format!("{selector_prefix}-spinner");
    let inc_id = SharedString::from(format!("{id_prefix}-inc"));
    let dec_id = SharedString::from(format!("{id_prefix}-dec"));
    let inc_selector = format!("{selector_prefix}-inc");
    let dec_selector = format!("{selector_prefix}-dec");

    div()
        .debug_selector(move || spinner_selector.clone())
        .w(NUMBER_SPINNER_WIDTH)
        .h_full()
        .flex_shrink_0()
        .border_l_1()
        .border_color(theme.border)
        .bg(theme.elevated)
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(number_spinner_button(
            inc_id,
            inc_selector,
            Icon::ChevronUp,
            theme,
            on_inc,
        ))
        .child(div().h(px(1.0)).w_full().flex_shrink_0().bg(theme.border))
        .child(number_spinner_button(
            dec_id,
            dec_selector,
            Icon::ChevronDown,
            theme,
            on_dec,
        ))
}

/// Human-friendly byte count (`4.2 KB`, `12.8 MB`, `512 B`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats integers with comma grouping (`12,480`) for scannable telemetry.
pub fn format_count(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::{ButtonTone, WindowsCaptionButtonKind, icon_button_style};
    use crate::ui::theme::Theme;
    use gpui::WindowControlArea;
    use nox::config::Config;

    #[test]
    fn windows_caption_buttons_map_to_expected_control_areas_and_glyphs() {
        assert_eq!(
            WindowsCaptionButtonKind::Minimize.control_area(),
            WindowControlArea::Min
        );
        assert_eq!(WindowsCaptionButtonKind::Minimize.glyph(), "\u{e921}");
        assert_eq!(
            WindowsCaptionButtonKind::Maximize.control_area(),
            WindowControlArea::Max
        );
        assert_eq!(WindowsCaptionButtonKind::Maximize.glyph(), "\u{e922}");
        assert_eq!(
            WindowsCaptionButtonKind::Restore.control_area(),
            WindowControlArea::Max
        );
        assert_eq!(WindowsCaptionButtonKind::Restore.glyph(), "\u{e923}");
        assert_eq!(
            WindowsCaptionButtonKind::Close.control_area(),
            WindowControlArea::Close
        );
        assert_eq!(WindowsCaptionButtonKind::Close.glyph(), "\u{e8bb}");
    }

    #[test]
    fn disabled_icon_button_style_is_non_interactive_and_distinct_from_primary() {
        let theme = Theme::from_config_with_fonts(&Config::defaults(), &[]);
        let primary = icon_button_style(ButtonTone::Primary, &theme);
        let disabled = icon_button_style(ButtonTone::Disabled, &theme);

        assert!(primary.interactive);
        assert_eq!(primary.opacity, None);
        assert_eq!(primary.bg, theme.accent);
        assert_eq!(primary.border, theme.accent);
        assert_eq!(primary.fg, theme.on_accent);
        assert_ne!(primary.hover_bg, primary.bg);

        assert!(!disabled.interactive);
        assert_eq!(disabled.opacity, Some(0.6));
        assert_eq!(disabled.bg, theme.elevated);
        assert_eq!(disabled.border, theme.border);
        assert_eq!(disabled.fg, theme.muted);
        assert_eq!(disabled.hover_bg, disabled.bg);
        assert_eq!(disabled.hover_fg, disabled.fg);
        assert_ne!(disabled.bg, primary.bg);
    }
}
