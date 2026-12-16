//! Settings page. Phase 1: appearance and version info.

use gpui_kit::component::{
    ActiveTheme,
    form::{Field, Form},
    radio::RadioGroup,
    v_flex,
};
use gpui_kit::*;

use crate::appearance::{self, Appearance};

pub fn render(cx: &App) -> impl IntoElement {
    let selected = Appearance::ALL
        .iter()
        .position(|appearance| *appearance == appearance::current(cx));

    v_flex().gap_6().child(
        Form::new()
            .child(
                Field::new().label("Appearance").child(
                    RadioGroup::new("appearance")
                        .children(Appearance::ALL.map(Appearance::label))
                        .selected_index(selected)
                        .on_change(|index: &usize, window, cx| {
                            if let Some(choice) = Appearance::ALL.get(*index) {
                                appearance::set(*choice, window, cx);
                            }
                        }),
                ),
            )
            .child(
                Field::new().label("Version").child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!(
                            "{} (protocol {})",
                            env!("CARGO_PKG_VERSION"),
                            nebula_core::PROTOCOL_VERSION
                        )),
                ),
            ),
    )
}
