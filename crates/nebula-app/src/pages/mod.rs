//! The destinations in the sidebar.

pub mod settings;

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Icon, StyledExt as _,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle},
    v_flex,
};
use gpui_kit::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Folders,
    Devices,
    Activity,
    Settings,
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Folders, Page::Devices, Page::Activity, Page::Settings];

    pub fn title(self) -> &'static str {
        match self {
            Page::Folders => "Folders",
            Page::Devices => "Devices",
            Page::Activity => "Activity",
            Page::Settings => "Settings",
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Folders => IconName::Folder,
            Page::Devices => IconName::Laptop,
            Page::Activity => IconName::Activity,
            Page::Settings => IconName::Settings,
        }
    }
}

/// Page header shared by every destination: the title, plus an optional
/// one-line description in muted text.
pub fn header(page: Page, description: Option<&'static str>, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(div().text_xl().font_semibold().child(page.title()))
        .children(description.map(|text| {
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(text)
        }))
}

/// Centered empty state for a page that has nothing to show yet.
pub fn empty_state(
    icon: IconName,
    title: &'static str,
    description: &'static str,
) -> impl IntoElement {
    Empty::new().flex_1().header(
        EmptyHeader::new()
            .media(
                EmptyMedia::new()
                    .with_variant(EmptyMediaVariant::Icon)
                    .child(Icon::new(icon)),
            )
            .title(EmptyTitle::new().child(title))
            .description(EmptyDescription::new().child(description)),
    )
}

pub fn folders() -> impl IntoElement {
    empty_state(
        IconName::FolderSync,
        "No folders yet",
        "Nothing is shared until you add a folder. Only the folders you add here ever leave this computer.",
    )
}

pub fn devices() -> impl IntoElement {
    empty_state(
        IconName::Laptop,
        "No other devices yet",
        "Pair your other computers to sync folders between them. Pairing isn't available in this build yet.",
    )
}

pub fn activity() -> impl IntoElement {
    empty_state(
        IconName::Activity,
        "No activity yet",
        "Changes, transfers and conflicts in your folders will appear here.",
    )
}
