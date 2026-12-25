use gpui_kit::{
    App, ClickEvent, Div, FontWeight, InteractiveElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, Window,
    assets::IconName,
    component::{ActiveTheme, Icon, Sizable},
    div, px, rgb,
};

use crate::theme::colors;

const HEADER_HEIGHT_PX: f32 = 36.;

pub fn header() -> Div {
    div()
        .flex_shrink_0()
        .w_full()
        .h(px(HEADER_HEIGHT_PX))
        .px_4()
        .flex()
        .items_center()
        .justify_between()
}

pub fn title(name: &'static str) -> Div {
    div()
        .flex_shrink_0()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors::SELECTION))
        .child(name)
}

pub fn collapsible_title(
    name: &'static str,
    open: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let chevron = if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    div()
        .id(name)
        .flex()
        .items_center()
        .gap_1()
        .cursor_pointer()
        .on_click(on_toggle)
        .child(title(name))
        .child(
            Icon::new(chevron)
                .xsmall()
                .text_color(cx.theme().muted_foreground),
        )
}
