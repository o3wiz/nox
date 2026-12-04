use gpui::{
    App, ColorExt, Font, FontFallbacks, Hsla, Pixels, SharedString, font, px, rgb, rgb_to_hsla,
};
use nox::config::{self, Command, Config};
use std::collections::HashMap;

const UI_FONT_PREFERENCES: &[&str] = &[
    "SF Pro Text",
    "Inter",
    "IBM Plex Sans",
    "SF Pro Display",
    ".AppleSystemUIFont",
    ".SF NS",
    "Segoe UI",
    "Helvetica Neue",
    "Arial",
];

const MONO_FONT_PREFERENCES: &[&str] = &[
    "JetBrains Mono",
    "SauceCodePro Nerd Font Mono",
    "SauceCodePro NFM",
    "Fira Code",
    "IBM Plex Mono",
    "Cascadia Code",
    "Menlo",
    "Consolas",
    "DejaVu Sans Mono",
];

const SYMBOL_FONT_FALLBACKS: &[&str] = &[
    "Apple Symbols",
    "Lucida Grande",
    "Menlo",
    "Segoe UI Symbol",
    "DejaVu Sans",
    "Noto Sans Symbols 2",
    "Noto Sans Symbols",
];

const WINDOWS_CAPTION_FONT_PREFERENCES: &[&str] = &["Segoe Fluent Icons", "Segoe MDL2 Assets"];

/// Consistent icon sizes (in logical pixels) matching the 4/8px design rhythm.
pub const ICON_XS: Pixels = px(13.0);
pub const ICON_SM: Pixels = px(15.0);
pub const ICON_MD: Pixels = px(17.0);
pub const ICON_HERO: Pixels = px(32.0);

/// Resolved design tokens derived from `Config`.
#[derive(Clone)]
pub struct Theme {
    pub ui_font: SharedString,
    pub ui_fallbacks: FontFallbacks,
    pub ui_size: Pixels,
    pub small_size: Pixels,
    pub xs_size: Pixels,
    pub mono_font: SharedString,
    pub mono_fallbacks: FontFallbacks,
    pub mono_size: Pixels,
    pub windows_caption_font: Option<SharedString>,

    pub background: Hsla,
    pub panel: Hsla,
    pub elevated: Hsla,
    pub hover: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub accent_subtle: Hsla,
    pub accent_border: Hsla,
    pub selection: Hsla,
    pub selection_soft: Hsla,
    pub text_selection: Hsla,
    pub text_selection_soft: Hsla,
    pub border: Hsla,
    pub danger: Hsla,
    pub danger_subtle: Hsla,
    pub warning: Hsla,
    pub match_highlight_bg: Hsla,
    pub match_highlight_fg: Hsla,

    pub shortcuts: HashMap<Command, SharedString>,
}

impl Theme {
    pub fn from_config(config: &Config, cx: &App) -> Self {
        let installed = cx.text_system().all_font_names();
        Self::from_config_with_fonts(config, &installed)
    }

    pub fn from_config_with_fonts(config: &Config, installed_fonts: &[String]) -> Self {
        let a = &config.appearance;
        let bg_hex = config::color(&a.background).unwrap();
        let panel_hex = config::color(&a.panel).unwrap();
        let fg_hex = config::color(&a.foreground).unwrap();
        let muted_hex = config::color(&a.muted).unwrap();
        let accent_hex = config::color(&a.accent).unwrap();
        let selection_hex = config::color(&a.selection).unwrap();
        let text_selection_hex = config::color(&a.text_selection_color).unwrap();
        let text_selection_opacity = a.text_selection_opacity.clamp(0.0, 1.0);
        let border_hex = config::color(&a.border).unwrap();
        let match_fg_hex = config::color(&a.match_foreground).unwrap();
        let match_bg_hex = config::color(&a.match_background).unwrap();
        let danger_hex = 0xF38BA8;
        let warning_hex = 0xF9D58B;

        let background = rgb_to_hsla(rgb(bg_hex));
        let panel = rgb_to_hsla(rgb(panel_hex));
        let foreground = rgb_to_hsla(rgb(fg_hex));
        let muted = rgb_to_hsla(rgb(muted_hex));
        let accent = rgb_to_hsla(rgb(accent_hex));
        let selection = rgb_to_hsla(rgb(selection_hex));
        let text_selection_base = rgb_to_hsla(rgb(text_selection_hex));
        let text_selection = text_selection_base.opacity(text_selection_opacity);
        let text_selection_soft = text_selection_base.opacity(text_selection_opacity * 0.55);
        let border = rgb_to_hsla(rgb(border_hex));

        // Derive elevation, hover, and semantic tints cleanly from user tokens in RGB space.
        let elevated = mix_hex(panel_hex, fg_hex, 0.045);
        let hover = mix_hex(panel_hex, fg_hex, 0.09);
        let selection_soft = mix_hex(bg_hex, selection_hex, 0.45);
        let accent_subtle = mix_hex(panel_hex, accent_hex, 0.16);
        let accent_border = mix_hex(border_hex, accent_hex, 0.45);
        let on_accent = contrast_ink(accent_hex);

        let danger = rgb_to_hsla(rgb(danger_hex));
        let danger_subtle = mix_hex(panel_hex, danger_hex, 0.14);
        let warning = rgb_to_hsla(rgb(warning_hex));
        let match_highlight_bg = rgb_to_hsla(rgb(match_bg_hex));
        let match_highlight_fg = rgb_to_hsla(rgb(match_fg_hex));

        let ui_font = resolve_font(&a.ui_font_family, UI_FONT_PREFERENCES, installed_fonts);
        let mono_font = resolve_font(&a.font_family, MONO_FONT_PREFERENCES, installed_fonts);

        let ui_fallbacks = build_fallbacks(&ui_font, UI_FONT_PREFERENCES, installed_fonts);
        let mono_fallbacks = build_fallbacks(&mono_font, MONO_FONT_PREFERENCES, installed_fonts);
        let windows_caption_font =
            resolve_windows_caption_font(installed_fonts).map(SharedString::from);

        let mut shortcuts = HashMap::new();
        for binding in &config.keyboard.bindings {
            shortcuts
                .entry(binding.action)
                .or_insert_with(|| SharedString::from(format_shortcut(&binding.keys)));
        }

        Self {
            ui_font: SharedString::from(ui_font),
            ui_fallbacks,
            ui_size: px(a.ui_font_size),
            small_size: px((a.ui_font_size - 1.5).max(10.5)),
            xs_size: px((a.ui_font_size - 2.0).max(10.0)),
            mono_font: SharedString::from(mono_font),
            mono_fallbacks,
            mono_size: px(a.font_size),
            windows_caption_font,
            background,
            panel,
            elevated,
            hover,
            foreground,
            muted,
            accent,
            on_accent,
            accent_subtle,
            accent_border,
            selection,
            selection_soft,
            text_selection,
            text_selection_soft,
            border,
            danger,
            danger_subtle,
            warning,
            match_highlight_bg,
            match_highlight_fg,
            shortcuts,
        }
    }

    pub fn ui_font_spec(&self) -> Font {
        let mut spec = font(self.ui_font.clone());
        spec.fallbacks = Some(self.ui_fallbacks.clone());
        spec
    }

    pub fn mono_font_spec(&self) -> Font {
        let mut spec = font(self.mono_font.clone());
        spec.fallbacks = Some(self.mono_fallbacks.clone());
        spec
    }

    pub fn shortcut(&self, command: Command) -> Option<SharedString> {
        self.shortcuts.get(&command).cloned()
    }
}

/// Resolves a configured font family against installed system fonts.
/// Generic placeholders (`monospace`, `sans-serif`, `system`) or unavailable fonts
/// gracefully promote to the highest-craft installed font in `preferences`.
pub fn resolve_font(configured: &str, preferences: &[&str], installed: &[String]) -> String {
    let trimmed = configured.trim();
    let is_generic = trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("monospace")
        || trimmed.eq_ignore_ascii_case("sans-serif")
        || trimmed.eq_ignore_ascii_case("system")
        || trimmed.eq_ignore_ascii_case("auto");

    if !is_generic {
        if let Some(exact) = find_installed(trimmed, installed) {
            return exact;
        }
        // In headless tests or platforms without font enumeration, keep explicit config.
        if installed.is_empty() {
            return trimmed.to_owned();
        }
    }

    for candidate in preferences {
        if let Some(found) = find_installed(candidate, installed) {
            return found;
        }
    }

    if trimmed.is_empty() {
        preferences[0].to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn resolve_windows_caption_font(installed: &[String]) -> Option<String> {
    WINDOWS_CAPTION_FONT_PREFERENCES
        .iter()
        .find_map(|candidate| find_installed(candidate, installed))
}

fn find_installed(name: &str, installed: &[String]) -> Option<String> {
    installed
        .iter()
        .find(|font| font.eq_ignore_ascii_case(name))
        .cloned()
}

fn build_fallbacks(primary: &str, preferences: &[&str], installed: &[String]) -> FontFallbacks {
    let mut list: Vec<String> = Vec::new();
    for candidate in preferences.iter().chain(SYMBOL_FONT_FALLBACKS.iter()) {
        if candidate.eq_ignore_ascii_case(primary)
            || list
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(candidate))
        {
            continue;
        }
        if let Some(found) = find_installed(candidate, installed) {
            list.push(found);
        }
    }
    FontFallbacks::from_fonts(list)
}

fn mix_hex(base: u32, over: u32, alpha: f32) -> Hsla {
    let blend = |b: u32, o: u32| -> u32 {
        let mixed = (b as f32 * (1.0 - alpha) + o as f32 * alpha).round();
        mixed.clamp(0.0, 255.0) as u32
    };
    let r = blend((base >> 16) & 0xFF, (over >> 16) & 0xFF);
    let g = blend((base >> 8) & 0xFF, (over >> 8) & 0xFF);
    let b = blend(base & 0xFF, over & 0xFF);
    rgb_to_hsla(rgb((r << 16) | (g << 8) | b))
}

/// Computes WCAG 2.1 sRGB relative luminance in `0.0..=1.0`.
fn relative_luminance(hex: u32) -> f32 {
    let linear = |channel: u32| {
        let s = channel as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let r = linear((hex >> 16) & 0xFF);
    let g = linear((hex >> 8) & 0xFF);
    let b = linear(hex & 0xFF);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Picks dark or light ink with strong WCAG contrast on top of an accent fill.
fn contrast_ink(hex: u32) -> Hsla {
    if relative_luminance(hex) > 0.35 {
        rgb_to_hsla(rgb(0x0B1016))
    } else {
        rgb_to_hsla(rgb(0xF8FAFC))
    }
}

/// Converts a GPUI keybinding sequence (e.g. `secondary-o`, `alt-shift--`) into a concise keycap label.
pub fn format_shortcut(keys: &str) -> String {
    let mac = cfg!(target_os = "macos");
    keys.split_whitespace()
        .map(|stroke| {
            let parts = split_keystroke_tokens(stroke);
            let mut out = Vec::with_capacity(parts.len());
            for part in parts {
                let token = match part.to_ascii_lowercase().as_str() {
                    "secondary" => {
                        if mac {
                            "⌘".to_owned()
                        } else {
                            "Ctrl".to_owned()
                        }
                    }
                    "cmd" | "super" | "win" => {
                        if mac {
                            "⌘".to_owned()
                        } else if cfg!(target_os = "windows") {
                            "Win".to_owned()
                        } else {
                            "Super".to_owned()
                        }
                    }
                    "ctrl" | "control" => {
                        if mac {
                            "⌃".to_owned()
                        } else {
                            "Ctrl".to_owned()
                        }
                    }
                    "shift" => {
                        if mac {
                            "⇧".to_owned()
                        } else {
                            "Shift".to_owned()
                        }
                    }
                    "alt" | "opt" => {
                        if mac {
                            "⌥".to_owned()
                        } else {
                            "Alt".to_owned()
                        }
                    }
                    "enter" => "↵".to_owned(),
                    "escape" => "Esc".to_owned(),
                    "tab" => "⇥".to_owned(),
                    "backspace" => {
                        if mac {
                            "⌫".to_owned()
                        } else {
                            "Backspace".to_owned()
                        }
                    }
                    "up" => "↑".to_owned(),
                    "down" => "↓".to_owned(),
                    "left" => "←".to_owned(),
                    "right" => "→".to_owned(),
                    "home" => "Home".to_owned(),
                    "end" => "End".to_owned(),
                    "pageup" => "PgUp".to_owned(),
                    "pagedown" => "PgDn".to_owned(),
                    other => other.to_ascii_uppercase(),
                };
                out.push(token);
            }
            if mac { out.join("") } else { out.join("+") }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_keystroke_tokens(stroke: &str) -> Vec<&str> {
    if stroke == "-" {
        return vec!["-"];
    }
    if let Some(prefix) = stroke.strip_suffix("--") {
        let mut parts: Vec<&str> = if prefix.is_empty() {
            Vec::new()
        } else {
            prefix.split('-').filter(|part| !part.is_empty()).collect()
        };
        parts.push("-");
        parts
    } else {
        stroke.split('-').collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_windows_caption_font_preferring_fluent_over_mdl2() {
        let config = Config::defaults();

        let win11 = Theme::from_config_with_fonts(
            &config,
            &[
                "Segoe UI".into(),
                "Segoe MDL2 Assets".into(),
                "Segoe Fluent Icons".into(),
            ],
        );
        assert_eq!(
            win11.windows_caption_font.as_deref(),
            Some("Segoe Fluent Icons")
        );

        let win10 = Theme::from_config_with_fonts(
            &config,
            &["Segoe UI".into(), "segoe mdl2 assets".into()],
        );
        assert_eq!(
            win10.windows_caption_font.as_deref(),
            Some("segoe mdl2 assets")
        );

        let fallback = Theme::from_config_with_fonts(&config, &["Segoe UI".into()]);
        assert_eq!(fallback.windows_caption_font, None);
    }
}
