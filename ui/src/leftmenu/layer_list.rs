use std::{collections::BTreeSet, task::Context};

use gpui_kit::{
    InteractiveElement, ParentElement, Render, StatefulInteractiveElement, Styled, div,
    layer_shell::Layer, px, rgb,
};

use crate::colors;

#[derive(Debug, Clone)]
pub struct LayerList {
    pub layers: BTreeSet<i16>,
}

impl Render for LayerList {
    fn render(
        &mut self,
        _window: &mut gpui_kit::Window,
        _cx: &mut gpui_kit::prelude::Context<Self>,
    ) -> impl gpui_kit::prelude::IntoElement {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .children(self.layers.iter().map(|&layer| layer_row(layer)))
    }
}

fn layer_row(layer: i16) -> impl gpui_kit::prelude::IntoElement {
    div()
        .id(format!("toggle_layer_visibility_{layer}"))
        .w_full()
        .h(px(24.))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .on_click(move |_, _, _| println!("Layer {layer}"))
        .child(
            div()
                .size(px(12.))
                .rounded_sm()
                .bg(colors::layer_color(layer)),
        )
        .child(
            div()
                .text_color(rgb(colors::SELECTION))
                .child(format!("Layer {layer}")),
        )
}
