use std::collections::BTreeSet;

use gpui_kit::{
    ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
    component::{
        ActiveTheme, IconName, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{cell_view::CellView, colors, layers};

const HIDDEN_OPACITY: f32 = 0.45;

pub struct LayerList {
    cell_view: Entity<CellView>,
    layers: BTreeSet<i16>,
}

impl LayerList {
    pub fn new(cell_view: Entity<CellView>, layers: BTreeSet<i16>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self { cell_view, layers }
    }

    fn layer_row(&self, layer: i16, cx: &Context<Self>) -> impl IntoElement + use<> {
        let visible = self.cell_view.read(cx).is_layer_visible(layer);
        let selected = self.cell_view.read(cx).is_layer_selected(layer);
        let hover_color = if selected {
            colors::LAYER_ROW_SELECTED_HOVER
        } else {
            colors::LAYER_ROW_HOVER
        };
        let row_view = self.cell_view.clone();
        let opacity = if visible { 1. } else { HIDDEN_OPACITY };
        let cell_view = self.cell_view.clone();
        let toggle_style = ButtonCustomVariant::new(cx)
            .foreground(rgb(colors::SELECTION).into())
            .hover(rgb(colors::TOGGLE_HOVER).into())
            .active(rgb(colors::TOGGLE_ACTIVE).into());

        div()
            .id(format!("layer_row_{layer}"))
            .cursor_pointer()
            .when(selected, |row| row.bg(rgb(colors::LAYER_ROW_SELECTED)))
            .hover(move |row| row.bg(rgb(hover_color)))
            .on_click(move |event: &ClickEvent, _, cx| {
                let modifiers = event.modifiers();
                let extend = modifiers.shift || modifiers.secondary(cx);
                row_view.update(cx, |view, cx| view.select_layer(layer, extend, cx))
            })
            .w_full()
            .h(px(28.))
            .rounded(px(4.))
            .flex_shrink_0()
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(13.))
            .text_color(rgb(colors::SELECTION))
            .child(
                div()
                    .size(px(14.))
                    .flex_shrink_0()
                    .rounded(px(3.))
                    .bg(colors::layer_color(layer))
                    .opacity(opacity),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .opacity(opacity)
                    .child(layers::name(layer)),
            )
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .opacity(opacity)
                    .child(layer.to_string()),
            )
            .child(
                Button::new(format!("toggle_layer_visibility_{layer}"))
                    .custom(toggle_style)
                    .cursor_pointer()
                    .xsmall()
                    .icon(if visible {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    })
                    .tooltip(if visible { "Hide layer" } else { "Show layer" })
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        cell_view.update(cx, |view, cx| view.toggle_layer(layer, cx))
                    }),
            )
    }
}

impl Render for LayerList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("layer-list")
            .size_full()
            .overflow_y_scroll()
            .px_2()
            .pb_2()
            .flex()
            .flex_col()
            .children(self.layers.iter().map(|&layer| self.layer_row(layer, cx)))
    }
}
