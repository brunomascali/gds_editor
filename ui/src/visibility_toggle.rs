use gpui_kit::{
    App, ElementId, Styled,
    component::{
        IconName, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    rgb,
};

use crate::colors;

pub fn visibility_toggle(id: impl Into<ElementId>, visible: bool, cx: &App) -> Button {
    let style = ButtonCustomVariant::new(cx)
        .foreground(rgb(colors::SELECTION).into())
        .hover(rgb(colors::TOGGLE_HOVER).into())
        .active(rgb(colors::TOGGLE_ACTIVE).into());

    Button::new(id)
        .custom(style)
        .cursor_pointer()
        .xsmall()
        .icon(if visible {
            IconName::Eye
        } else {
            IconName::EyeOff
        })
}
