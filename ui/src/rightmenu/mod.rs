pub mod layer_list;

use gpui_kit::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, rgb};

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
            .child(self.layer_list.clone())
    }
}
