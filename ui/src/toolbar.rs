use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        toolbar::Toolbar as KitToolbar,
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    cell_view::{CellView, SAVE_PATH},
    colors,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Draw,
}

pub struct Toolbar {
    cell_view: Entity<CellView>,
}

impl Toolbar {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self { cell_view }
    }

    fn tool_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        tooltip: &'static str,
        tool: Tool,
        cx: &Context<Self>,
    ) -> Button {
        let cell_view = self.cell_view.clone();
        let active = self.cell_view.read(cx).tool() == tool;

        toolbar_button(id, label, icon)
            .when(active, |button| button.custom(active_style(cx)))
            .tooltip(tooltip)
            .selected(active)
            .on_click(move |_, _, cx| cell_view.update(cx, |view, cx| view.set_tool(tool, cx)))
    }

    fn action_button(
        &self,
        id: &'static str,
        label: &'static str,
        icon: IconName,
        tooltip: impl Into<SharedString>,
        action: fn(&mut CellView, &mut Context<CellView>),
    ) -> Button {
        let cell_view = self.cell_view.clone();

        toolbar_button(id, label, icon)
            .tooltip(tooltip)
            .on_click(move |_, _, cx| cell_view.update(cx, |view, cx| action(view, cx)))
    }
}

fn active_style(cx: &App) -> ButtonCustomVariant {
    let accent = rgb(colors::ACCENT).into();
    ButtonCustomVariant::new(cx)
        .color(accent)
        .foreground(rgb(colors::ACCENT_TEXT).into())
        .hover(accent)
        .active(accent)
}

fn toolbar_button(id: &'static str, label: &'static str, icon: IconName) -> Button {
    Button::new(id).ghost().icon(icon).label(label)
}

fn divider() -> impl IntoElement {
    div()
        .flex_shrink_0()
        .w(px(1.))
        .h(px(18.))
        .mx(px(6.))
        .bg(rgb(colors::BORDER))
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let has_selection = cell_view.selected_count() > 0;
        let can_undo = cell_view.can_undo();

        div()
            .bg(rgb(colors::TOOLBAR))
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .flex_shrink_0()
            .h(px(40.))
            .w_full()
            .flex()
            .items_center()
            .px(px(8.))
            .child(
                KitToolbar::new("cell-toolbar")
                    .small()
                    .child(self.tool_button(
                        "tool-select",
                        "Select",
                        IconName::MousePointer2,
                        "Select polygons (Shift+click for several)",
                        Tool::Select,
                        cx,
                    ))
                    .child(self.tool_button(
                        "tool-move",
                        "Move",
                        IconName::Move,
                        "Move polygons: click to pick up, click to place (Esc cancels)",
                        Tool::Move,
                        cx,
                    ))
                    .child(
                        self.tool_button(
                            "tool-draw",
                            "Draw",
                            IconName::VectorPolygon,
                            "Draw polygons (not available yet)",
                            Tool::Draw,
                            cx,
                        )
                        .disabled(true),
                    )
                    .content(divider())
                    .child(
                        self.action_button(
                            "undo",
                            "Undo",
                            IconName::Undo2,
                            "Undo the last edit (Ctrl+Z)",
                            |view, cx| view.undo(cx),
                        )
                        .disabled(!can_undo),
                    )
                    .child(
                        self.action_button(
                            "delete",
                            "Delete",
                            IconName::Trash,
                            "Delete the selection (Del)",
                            |view, cx| view.delete_polygon(cx),
                        )
                        .disabled(!has_selection),
                    )
                    .content(divider())
                    .child(self.action_button(
                        "save",
                        "Save",
                        IconName::Save,
                        format!("Save to {SAVE_PATH} (Ctrl+S)"),
                        |view, cx| view.save(cx),
                    )),
            )
    }
}
