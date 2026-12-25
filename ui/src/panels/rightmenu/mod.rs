pub mod layer_list;
pub mod transistor_list;

use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    component::separator::Separator, div, rgb,
};

use crate::{
    panels::rightmenu::{layer_list::LayerList, transistor_list::TransistorList},
    theme::colors,
};

pub struct RightMenu {
    pub layer_list: Entity<LayerList>,
    pub transistor_list: Entity<TransistorList>,
}

impl Render for RightMenu {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::RIGHTMENU))
            .child(div().flex_1().min_h_0().child(self.layer_list.clone()))
            .child(Separator::horizontal().color(rgb(colors::BORDER)))
            .child(div().flex_1().min_h_0().child(self.transistor_list.clone()))
    }
}
