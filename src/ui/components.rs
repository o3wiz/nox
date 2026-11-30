use super::{
    icons::Icon,
    theme::{ICON_SM, Theme},
};
use gpui::{prelude::*, *};
use std::time::Duration;

pub const TOOLTIP_DELAY: Duration = Duration::from_millis(220);

/// Standard height for single-line settings inputs, badges, and swatch buttons.
pub const CONTROL_HEIGHT: Pixels = px(28.0);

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Ghost,
    Active,
    Primary,
    Subtle,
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
    let (bg, border, fg, hover_bg, hover_fg) = match tone {
        ButtonTone::Ghost => (
            gpui::transparent_black(),
            gpui::transparent_black(),
            theme.muted,
            theme.hover,
            theme.foreground,
        ),
        ButtonTone::Subtle => (
            theme.elevated,
            theme.border,
            theme.foreground,
            theme.hover,
            theme.foreground,
        ),
        ButtonTone::Active => (
            theme.accent_subtle,
            theme.accent_border,
            theme.accent,
            theme.accent_subtle,
            theme.accent,
        ),
        ButtonTone::Primary => (
            theme.accent,
            theme.accent,
            theme.on_accent,
            theme.accent.opacity(0.88),
            theme.on_accent,
        ),
    };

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
        .border_color(border)
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(
            icon.element(ICON_SM, fg)
                .group_hover(id, move |s| s.text_color(hover_fg)),
        )
        .tooltip_show_delay(TOOLTIP_DELAY)
        .tooltip(move |_window, cx| {
            Tooltip::view(tooltip.clone(), shortcut.clone(), tip_theme.clone(), cx)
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
        .tooltip_show_delay(TOOLTIP_DELAY)
        .tooltip(move |_window, cx| {
            Tooltip::view(tooltip.clone(), shortcut.clone(), tip_theme.clone(), cx)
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
