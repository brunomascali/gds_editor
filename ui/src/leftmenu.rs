use gpui_kit::{Entity, Render, Styled, div, rgb};

use crate::{cell::CellView, colors};

pub struct LeftMenu {}

impl Render for LeftMenu {
    fn render(
        &mut self,
        _window: &mut gpui_kit::Window,
        _cx: &mut gpui_kit::prelude::Context<Self>,
    ) -> impl gpui_kit::prelude::IntoElement {
        div().h_full().w_full().bg(rgb(colors::LEFTMENU))
    }
}
