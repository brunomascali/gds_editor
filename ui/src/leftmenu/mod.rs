pub mod cell_selector;

use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div, px, rgb,
};

use crate::{colors, leftmenu::cell_selector::CellSelector};

pub struct LeftMenu {
    pub cell_selector: Entity<CellSelector>,
}

impl Render for LeftMenu {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::LEFTMENU))
            .child(
                div()
                    .flex_shrink_0()
                    .px_4()
                    .py(px(8.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::SELECTION))
                    .child("Cell"),
            )
            .child(self.cell_selector.clone())
    }
}
