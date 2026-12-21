pub mod layer_list;

use gpui_kit::{Entity, ParentElement, Render, Styled, base::StyledExt, div, rgb};

use crate::{colors, rightmenu::layer_list::LayerList};

pub struct RightMenu {
    pub layer_list: Entity<LayerList>,
}

impl Render for RightMenu {
    fn render(
        &mut self,
        _window: &mut gpui_kit::Window,
        _cx: &mut gpui_kit::prelude::Context<Self>,
    ) -> impl gpui_kit::prelude::IntoElement {
        div()
            .size_full()
            .px_2()
            .flex()
            .flex_col()
            .bg(rgb(colors::RIGHTMENU))
            .child(self.layer_list.clone())
    }
}
