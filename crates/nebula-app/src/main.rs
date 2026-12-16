//! Nebula desktop app.
//!
//! The window is a sidebar workspace (see [`workspace::Workspace`]). Engine
//! state will arrive through `nebula-node` events; until that crate lands the
//! pages show their empty states.

// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod appearance;
mod assets;
mod pages;
mod workspace;

use gpui_kit::component::TitleBar;
use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            appearance::init(cx);

            let options = WindowOptions {
                // Window geometry is a platform boundary, so raw pixels are fine here.
                window_bounds: Some(WindowBounds::centered(None, size(px(960.), px(640.)), cx)),
                window_min_size: Some(size(px(640.), px(420.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| workspace::Workspace::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
