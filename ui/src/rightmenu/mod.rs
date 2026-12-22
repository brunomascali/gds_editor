pub mod layer_list;

use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div, px, rgb,
};

use crate::{colors, rightmenu::layer_list::LayerList};

pub struct RightMenu {
    pub layer_list: Entity<LayerList>,
}

impl Render for RightMenu {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::RIGHTMENU))
            .child(
                div()
                    .flex_shrink_0()
                    .px_4()
                    .py(px(8.))
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::SELECTION))
                    .child("Layers"),
            )
            .child(div().flex_1().min_h_0().child(self.layer_list.clone()))
    }
}
