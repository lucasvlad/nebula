//! Nebula desktop app.
//!
//! Phase 0 placeholder: opens a single window so CI proves the GPUI stack
//! builds on macOS, Windows and Linux. The real shell (sidebar, folders,
//! devices, activity, settings) arrives in Phase 1.

// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::*;

struct Welcome;

impl Render for Welcome {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .items_center()
            .justify_center()
            .child(div().text_2xl().child("Nebula"))
            .child(div().text_sm().child(format!(
                "v{} · protocol {}",
                env!("CARGO_PKG_VERSION"),
                nebula_core::PROTOCOL_VERSION
            )))
            .child(Button::new("start").primary().label("Coming soon"))
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(600.)), cx)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| Welcome)).detach_and_log_err(cx);
        cx.activate(true);
    });
}
