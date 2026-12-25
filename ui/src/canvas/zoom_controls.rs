use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, Styled,
    component::{
        Selectable, Sizable,
        button::{Button, ButtonVariants},
    },
    div, px, rgb,
};

use crate::{canvas::cell_view::CellView, theme::colors};

pub fn zoom_controls(labels_visible: bool, cx: &mut Context<CellView>) -> impl IntoElement + use<> {
    div()
        .id("zoom-controls")
        .absolute()
        .left(px(12.))
        .bottom(px(12.))
        .occlude()
        .capture_any_mouse_down(cx.listener(|view, _, _, _| view.cancel_press()))
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(colors::BORDER))
        .bg(rgb(colors::TOOLBAR))
        .child(zoom_button("zoom-out", "-", CellView::zoom_out, cx))
        .child(zoom_button(
            "zoom-fit",
            "Fit",
            |view, cx| view.fit_to_screen(cx),
            cx,
        ))
        .child(zoom_button("zoom-in", "+", CellView::zoom_in, cx))
        .child(
            zoom_button("toggle-labels", "Labels", CellView::toggle_labels, cx)
                .selected(labels_visible)
                .tooltip(if labels_visible {
                    "Hide labels"
                } else {
                    "Show labels"
                }),
        )
}

fn zoom_button(
    id: &'static str,
    label: &'static str,
    action: fn(&mut CellView, &mut Context<CellView>),
    cx: &mut Context<CellView>,
) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .label(label)
        .on_click(cx.listener(move |view, _, _, cx| action(view, cx)))
}
