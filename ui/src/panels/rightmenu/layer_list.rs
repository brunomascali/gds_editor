use gpui_kit::{
    Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, canvas, component::ActiveTheme, div,
    prelude::FluentBuilder, px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    panels::{
        section,
        visibility_toggle::{highlight_toggle, visibility_toggle},
    },
    rendering::painter,
    theme::{
        colors,
        layers::{self, LayerStyle},
    },
};

const HIDDEN_OPACITY: f32 = 0.45;
const NUMBER_WIDTH_PX: f32 = 26.;

pub struct LayerList {
    cell_view: Entity<CellView>,
    open: bool,
}

impl LayerList {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self {
            cell_view,
            open: true,
        }
    }

    fn header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let visible = self.cell_view.read(cx).all_layers_visible();
        let cell_view = self.cell_view.clone();

        section::header()
            .child(section::collapsible_title(
                "Layers",
                self.open,
                cx.listener(|this, _, _, cx| {
                    this.open = !this.open;
                    cx.notify();
                }),
                cx,
            ))
            .child(
                visibility_toggle("toggle_all_layers_visibility", visible, cx)
                    .tooltip(if visible {
                        "Hide all layers"
                    } else {
                        "Show all layers"
                    })
                    .on_click(move |_, _, cx| {
                        cell_view.update(cx, |view, cx| view.toggle_all_layers(cx))
                    }),
            )
    }

    fn layer_row(&self, layer: i16, cx: &Context<Self>) -> impl IntoElement + use<> {
        let visible = self.cell_view.read(cx).is_layer_visible(layer);
        let active = self.cell_view.read(cx).is_layer_active(layer);
        let highlighted = self.cell_view.read(cx).is_layer_highlighted(layer);
        let hover_color = if active {
            colors::ROW_SELECTED_HOVER
        } else {
            colors::ROW_HOVER
        };
        let group = SharedString::from(format!("layer_row_group_{layer}"));
        let row_view = self.cell_view.clone();
        let highlight_view = self.cell_view.clone();
        let opacity = if visible { 1. } else { HIDDEN_OPACITY };
        let cell_view = self.cell_view.clone();

        div()
            .id(format!("layer_row_{layer}"))
            .group(group.clone())
            .cursor_pointer()
            .when(active, |row| row.bg(rgb(colors::ROW_SELECTED)))
            .hover(move |row| row.bg(rgb(hover_color)))
            .on_click(move |_, _, cx| {
                row_view.update(cx, |view, cx| view.set_active_layer(layer, cx))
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
            .child(swatch(layer).opacity(opacity))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .opacity(opacity)
                    .child(layers::name(layer)),
            )
            .child(
                shown_on_hover(&group, highlighted).child(
                    highlight_toggle(format!("toggle_layer_highlight_{layer}"), highlighted, cx)
                        .tooltip(if highlighted {
                            "Stop highlighting"
                        } else {
                            "Highlight layer"
                        })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            highlight_view
                                .update(cx, |view, cx| view.toggle_layer_highlight(layer, cx))
                        }),
                ),
            )
            .child(
                shown_on_hover(&group, !visible).child(
                    visibility_toggle(format!("toggle_layer_visibility_{layer}"), visible, cx)
                        .tooltip(if visible { "Hide layer" } else { "Show layer" })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cell_view.update(cx, |view, cx| view.toggle_layer(layer, cx))
                        }),
                ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .min_w(px(NUMBER_WIDTH_PX))
                    .text_right()
                    .text_color(cx.theme().muted_foreground)
                    .opacity(opacity)
                    .child(layer.to_string()),
            )
    }
}

fn shown_on_hover(group: &SharedString, always: bool) -> Div {
    div().flex_shrink_0().when(!always, |toggle| {
        toggle
            .invisible()
            .group_hover(group.clone(), |toggle| toggle.visible())
    })
}

pub fn swatch(layer: i16) -> Div {
    let style = layers::style(layer);
    let outline = colors::layer_outline_color(layer, false);

    div()
        .w(px(24.))
        .h(px(16.))
        .flex_shrink_0()
        .border_1()
        .border_color(outline)
        .when(style == LayerStyle::Dashed, |swatch| swatch.border_dashed())
        .when_some(colors::layer_fill_color(layer, false), |swatch, fill| {
            swatch.bg(fill)
        })
        .when(style == LayerStyle::Cut, |swatch| {
            swatch.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| painter::paint_cross(window, bounds, outline),
                )
                .size_full(),
            )
        })
}

impl Render for LayerList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layers = self.cell_view.read(cx).expanded_cell().layers();

        div()
            .w_full()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.header(cx))
            .when(self.open, |list| {
                list.child(
                    div()
                        .id("layer-list")
                        .min_h_0()
                        .overflow_y_scroll()
                        .px_2()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .children(layers.into_iter().map(|layer| self.layer_row(layer, cx))),
                )
            })
    }
}
