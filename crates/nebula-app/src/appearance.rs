//! Light / dark / follow-the-system appearance.
//!
//! The choice lives in a GPUI global so every window applies the same mode.
//! It is not persisted yet: that waits for the settings table in `nebula-store`.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

/// The user's appearance preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Appearance::System => "System",
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        }
    }
}

struct CurrentAppearance(Appearance);

impl Global for CurrentAppearance {}

pub fn init(cx: &mut App) {
    cx.set_global(CurrentAppearance(Appearance::default()));
}

pub fn current(cx: &App) -> Appearance {
    cx.try_global::<CurrentAppearance>()
        .map(|current| current.0)
        .unwrap_or_default()
}

/// Store a new preference and apply it to the theme.
pub fn set(appearance: Appearance, window: &mut Window, cx: &mut App) {
    cx.set_global(CurrentAppearance(appearance));
    apply(window, cx);
}

/// Re-apply the current preference. Call it when the system appearance changes.
pub fn apply(window: &mut Window, cx: &mut App) {
    match current(cx) {
        Appearance::System => Theme::sync_system_appearance(Some(window), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}
