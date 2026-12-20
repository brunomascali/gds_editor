use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    component::{
        ActiveTheme, Selectable, Sizable,
        button::{Button, ButtonVariants},
        toolbar::Toolbar as KitToolbar,
    },
    div, px, rgb,
};

use crate::{cell_view::CellView, colors};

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
        tool: Tool,
        cx: &mut Context<Self>,
    ) -> Button {
        let current = self.cell_view.read(cx).tool();
        let cell_view = self.cell_view.clone();

        Button::new(id)
            .ghost()
            .label(label)
            .selected(current == tool)
            .on_click(cx.listener(move |_, _, _, cx| {
                cell_view.update(cx, |view, cx| view.set_tool(tool, cx));
            }))
    }

    fn action_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: fn(&mut CellView, &mut Context<CellView>),
    ) -> Button {
        let cell_view = self.cell_view.clone();
        Button::new(id)
            .ghost()
            .label(label)
            .on_click(move |_, _, cx| cell_view.update(cx, |view, cx| action(view, cx)))
    }
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .bg(rgb(colors::TOOLBAR))
            .border_b_1()
            .border_color(theme.title_bar_border)
            .flex_shrink_0()
            .h(px(40.))
            .w_full()
            .flex()
            .items_center()
            .px(px(8.))
            .child(
                KitToolbar::new("cell-toolbar")
                    .small()
                    .child(self.tool_button("tool-select", "Select", Tool::Select, cx))
                    .child(self.tool_button("tool-move", "Move", Tool::Move, cx))
                    .child(self.tool_button("tool-draw", "Draw", Tool::Draw, cx))
                    .child(
                        self.action_button("delete", "Delete", |view, cx| view.delete_polygon(cx)),
                    )
                    .child(self.action_button("undo", "Undo", |view, cx| view.undo(cx)))
                    .child(self.action_button("fit", "Fit", |view, cx| view.fit_to_screen(cx)))
                    .child(self.action_button("save", "Save", |view, cx| view.save(cx))),
            )
    }
}
