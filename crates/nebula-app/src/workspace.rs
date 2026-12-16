//! The main window: title bar, sidebar navigation and the selected page.

use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme, Icon, StyledExt as _, TitleBar, h_flex,
    sidebar::{Sidebar, SidebarCollapsible, SidebarHeader, SidebarMenu, SidebarMenuItem},
    v_flex,
};
use gpui_kit::*;

use crate::appearance;
use crate::pages::{self, Page};

pub struct Workspace {
    page: Page,
    _appearance_observer: Subscription,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        appearance::apply(window, cx);
        // Follow the OS when the preference is "System".
        let observer = cx.observe_window_appearance(window, |_, window, cx| {
            appearance::apply(window, cx);
        });
        Self {
            page: Page::default(),
            _appearance_observer: observer,
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Sidebar<SidebarMenu> {
        let menu = SidebarMenu::new().children(Page::ALL.map(|page| {
            SidebarMenuItem::new(page.title())
                .icon(page.icon())
                .active(self.page == page)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = page;
                    cx.notify();
                }))
        }));

        Sidebar::new("navigation")
            .collapsible(SidebarCollapsible::None)
            .w_56()
            .header(
                SidebarHeader::new().child(
                    h_flex()
                        .gap_2()
                        .child(Icon::new(IconName::Orbit))
                        .child(div().font_semibold().child("Nebula")),
                ),
            )
            .child(menu)
    }

    fn page_body(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.page {
            Page::Folders => pages::folders().into_any_element(),
            Page::Devices => pages::devices().into_any_element(),
            Page::Activity => pages::activity().into_any_element(),
            Page::Settings => pages::settings::render(cx).into_any_element(),
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(TitleBar::new())
            .child(
                h_flex().flex_1().min_h_0().child(self.sidebar(cx)).child(
                    v_flex()
                        .id("page")
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .p_6()
                        .gap_6()
                        .child(pages::header(self.page, None, cx))
                        .child(self.page_body(cx)),
                ),
            )
    }
}
