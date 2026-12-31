use super::{
    Execute, SharedAppConfig, WindowLaunch,
    components::{ButtonTone, icon_button},
    icons::Icon,
    on_about_window_closed, open_or_focus_settings_window, spawn_new_workspace_window,
    theme::Theme,
    workspace_window_options,
};
use gpui::{prelude::*, *};
use nox::{
    APP_DESCRIPTION, APP_NAME, APP_VERSION,
    config::{Command, Config},
};

pub const ABOUT_WINDOW_WIDTH: f32 = 320.0;
pub const ABOUT_WINDOW_HEIGHT: f32 = 224.0;

pub struct AboutWindow {
    theme: Theme,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl AboutWindow {
    pub fn new(config: &Config, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = Theme::from_config(config, cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let subscriptions = vec![cx.on_release(|_, cx| {
            on_about_window_closed(cx);
        })];

        Self {
            theme,
            focus_handle,
            _subscriptions: subscriptions,
        }
    }

    pub fn version_label() -> String {
        format!("Version {APP_VERSION}")
    }

    pub fn apply_config_update(&mut self, config: &Config, cx: &mut Context<Self>) {
        self.theme = Theme::from_config(config, cx);
        cx.notify();
    }

    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        on_about_window_closed(cx);
        window.remove_window();
    }

    fn handle_action(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::CloseTab => self.close_window(window, cx),
            Command::Quit => cx.quit(),
            Command::OpenSettings => {
                if let Some(shared) = cx.try_global::<SharedAppConfig>() {
                    open_or_focus_settings_window(
                        shared.config.clone(),
                        shared.config_dir.clone(),
                        None,
                        cx,
                    );
                }
            }
            Command::NewWindow => {
                if let Some(shared) = cx.try_global::<SharedAppConfig>() {
                    let config = shared.config.clone();
                    let config_dir = shared.config_dir.clone();
                    let options = workspace_window_options(&config, None, cx);
                    spawn_new_workspace_window(
                        config,
                        config_dir,
                        WindowLaunch::NewWindow {
                            inputs: Vec::new(),
                            recent: None,
                            search_history: None,
                            results_height: None,
                            zoom_percent: None,
                        },
                        options,
                        cx,
                    );
                }
            }
            _ => {}
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            self.close_window(window, cx);
        }
    }
}

impl Render for AboutWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let has_transparent_titlebar = cfg!(target_os = "macos");
        let show_csd_bar = matches!(window.window_decorations(), Decorations::Client { .. });

        div()
            .id("about-window")
            .debug_selector(|| "about-window".into())
            .key_context("Workspace")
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
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key_down(event, window, cx);
            }))
            .when(has_transparent_titlebar || show_csd_bar, |root| {
                root.child(
                    div()
                        .h(px(32.0))
                        .px_2()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .window_control_area(WindowControlArea::Drag)
                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                            if matches!(window.window_decorations(), Decorations::Client { .. }) {
                                window.start_window_move();
                            }
                        })
                        .when(show_csd_bar, |bar| {
                            bar.child(
                                icon_button(
                                    "about-close",
                                    Icon::Close,
                                    "Close",
                                    None,
                                    ButtonTone::Ghost,
                                    t,
                                )
                                .debug_selector(|| "about-close".into())
                                .size(px(24.0))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.close_window(window, cx);
                                    },
                                )),
                            )
                        }),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px_6()
                    .pb_5()
                    .when(!has_transparent_titlebar && !show_csd_bar, |body| {
                        body.pt_5()
                    })
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(52.0))
                            .mb_1()
                            .rounded_xl()
                            .bg(t.accent_subtle)
                            .border_1()
                            .border_color(t.accent_border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Icon::NoxMark.element(px(28.0), t.accent)),
                    )
                    .child(
                        div()
                            .debug_selector(|| "about-name".into())
                            .text_size(px(18.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(t.foreground)
                            .child(APP_NAME),
                    )
                    .child(
                        div()
                            .debug_selector(|| "about-version".into())
                            .px_2p5()
                            .py_0p5()
                            .rounded_full()
                            .bg(t.elevated)
                            .border_1()
                            .border_color(t.border)
                            .font(t.mono_font_spec())
                            .text_size(t.small_size)
                            .text_color(t.foreground)
                            .child(Self::version_label()),
                    )
                    .child(
                        div()
                            .debug_selector(|| "about-description".into())
                            .mt_1()
                            .max_w(px(250.0))
                            .text_center()
                            .text_size(t.small_size)
                            .text_color(t.muted)
                            .child(APP_DESCRIPTION),
                    ),
            )
    }
}
