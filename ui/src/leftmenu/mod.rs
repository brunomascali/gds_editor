pub mod cell_selector;
pub mod properties;

use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled, Window,
    component::separator::Separator, div, px, rgb,
};

use crate::{
    colors,
    leftmenu::{cell_selector::CellSelector, properties::Properties},
};

pub struct LeftMenu {
    pub cell_selector: Entity<CellSelector>,
    pub properties: Entity<Properties>,
}

impl Render for LeftMenu {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::LEFTMENU))
            .child(section_title("Cell"))
            .child(self.cell_selector.clone())
            .child(
                div()
                    .w_full()
                    .pt(px(12.))
                    .pb(px(4.))
                    .child(Separator::horizontal().color(rgb(colors::GRID))),
            )
            .child(section_title("Properties"))
            .child(self.properties.clone())
    }
}

fn section_title(title: &'static str) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px_4()
        .py(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors::SELECTION))
        .child(title)
}
