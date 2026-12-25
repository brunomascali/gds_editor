use gpui_kit::{
    App, ElementId, Styled,
    assets::IconName,
    component::{
        Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    rgb,
};

use crate::theme::colors;

pub fn visibility_toggle(id: impl Into<ElementId>, visible: bool, cx: &App) -> Button {
    let icon = if visible {
        IconName::Eye
    } else {
        IconName::EyeOff
    };
    icon_toggle(id, icon, colors::SELECTION, cx)
}

pub fn highlight_toggle(id: impl Into<ElementId>, highlighted: bool, cx: &App) -> Button {
    let color = if highlighted {
        colors::ACCENT
    } else {
        colors::SELECTION
    };
    icon_toggle(id, IconName::Highlighter, color, cx)
}

fn icon_toggle(id: impl Into<ElementId>, icon: IconName, color: u32, cx: &App) -> Button {
    let style = ButtonCustomVariant::new(cx)
        .foreground(rgb(color).into())
        .hover(rgb(colors::TOGGLE_HOVER).into())
        .active(rgb(colors::TOGGLE_ACTIVE).into());

    Button::new(id)
        .custom(style)
        .cursor_pointer()
        .xsmall()
        .icon(icon)
}
