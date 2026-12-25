use std::collections::HashSet;

use gpui_kit::{
    App, BorrowAppContext, Context, Div, FontWeight, Global, InteractiveElement, ParentElement,
    Stateful, StatefulInteractiveElement, Styled,
    assets::IconName,
    component::{ActiveTheme, Icon, Sizable},
    div, px, rgb,
};

use crate::theme::colors;

const HEADER_HEIGHT_PX: f32 = 36.;

#[derive(Default)]
struct ClosedSections(HashSet<&'static str>);

impl Global for ClosedSections {}

pub fn is_open(name: &str, cx: &App) -> bool {
    cx.try_global::<ClosedSections>()
        .is_none_or(|closed| !closed.0.contains(name))
}

fn toggle(name: &'static str, cx: &mut App) {
    cx.update_default_global(|closed: &mut ClosedSections, _| {
        if !closed.0.remove(name) {
            closed.0.insert(name);
        }
    });
}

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

pub fn collapsible_title<V: 'static>(name: &'static str, cx: &Context<V>) -> Stateful<Div> {
    let chevron = if is_open(name, cx) {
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
        .on_click(cx.listener(move |_, _, _, cx| {
            toggle(name, cx);
            cx.notify();
        }))
        .child(title(name))
        .child(
            Icon::new(chevron)
                .xsmall()
                .text_color(cx.theme().muted_foreground),
        )
}
