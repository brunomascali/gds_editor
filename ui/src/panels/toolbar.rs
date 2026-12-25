use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Selectable, Side, Sizable,
        button::{Button, ButtonCustomVariant, ButtonVariants, DropdownButton},
        menu::PopupMenuItem,
        toolbar::Toolbar as KitToolbar,
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    editing::tool::{DrawMode, Tool},
    files,
    panels::menus,
    theme::colors,
};

pub const HEIGHT_PX: f32 = 40.;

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

        toolbar_button(id, icon)
            .label(label)
            .when(active, |button| button.custom(active_style(cx)))
            .tooltip(tooltip)
            .selected(active)
            .on_click(move |_, _, cx| cell_view.update(cx, |view, cx| view.set_tool(tool, cx)))
    }

    fn draw_button(&self, cx: &Context<Self>) -> DropdownButton {
        let mode = self.cell_view.read(cx).draw_mode();
        let button = self.tool_button(
            "tool-draw-mode",
            mode.label(),
            mode.icon(),
            mode.tooltip(),
            Tool::Draw,
            cx,
        );
        let cell_view = self.cell_view.clone();

        DropdownButton::new("tool-draw")
            .button(button)
            .menu_accessibility_label("Draw modes")
            .dropdown_menu(move |menu, _, _| {
                DrawMode::ALL
                    .into_iter()
                    .fold(menu.check_side(Side::Right), |menu, option| {
                        let cell_view = cell_view.clone();
                        menu.item(
                            PopupMenuItem::new(option.label())
                                .icon(option.icon())
                                .checked(option == mode)
                                .on_click(move |_, _, cx| {
                                    cell_view.update(cx, |view, cx| view.draw_with(option, cx))
                                }),
                        )
                    })
            })
    }

    fn save_button(&self) -> Button {
        let cell_view = self.cell_view.clone();

        toolbar_button("save", IconName::Save)
            .accessibility_label("Save")
            .tooltip("Save the file (Ctrl+S)")
            .on_click(move |_, window, cx| files::save(&cell_view, window, cx))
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

        toolbar_button(id, icon)
            .accessibility_label(label)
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

fn toolbar_button(id: &'static str, icon: IconName) -> Button {
    Button::new(id).ghost().small().compact().icon(icon)
}

pub fn divider() -> impl IntoElement {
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
        let can_redo = cell_view.can_redo();
        let locked = cell_view.is_locked();
        let title = menus::file_title(cell_view.path(), cell_view.is_modified());

        let tools = KitToolbar::new("cell-toolbar")
            .small()
            .content(self.tool_button(
                "tool-select",
                "Select",
                IconName::MousePointer2,
                "Select (S): click a polygon or drag a box around several (Shift adds), then drag an edge to resize",
                Tool::Select,
                cx,
            ))
            .content(
                self.tool_button(
                    "tool-move",
                    "Move",
                    IconName::Move,
                    "Move (M): click polygons to pick them up, click again to place them (Esc cancels)",
                    Tool::Move,
                    cx,
                )
                .disabled(locked),
            )
            .content(self.draw_button(cx).disabled(locked))
            .content(
                self.tool_button(
                    "tool-label",
                    "Label",
                    IconName::Type,
                    "Label (L): click where a new label goes, or click a label to rename it (Enter confirms, Esc cancels)",
                    Tool::Label,
                    cx,
                )
                .disabled(locked),
            )
            .content(self.tool_button(
                "tool-ruler",
                "Ruler",
                IconName::Ruler,
                "Ruler (R): measure between two clicks (Shift for a straight line, Esc removes all rulers)",
                Tool::Ruler,
                cx,
            ))
            .content(self.tool_button(
                "tool-net",
                "Net",
                IconName::Waypoints,
                "Net (N): click a wire to light up everything connected to it (click again for the one below, Esc clears)",
                Tool::Net,
                cx,
            ))
            .content(divider())
            .content(
                self.action_button(
                    "undo",
                    "Undo",
                    IconName::Undo2,
                    "Undo the last edit or measurement (Ctrl+Z)",
                    |view, cx| view.undo(cx),
                )
                .disabled(!can_undo),
            )
            .content(
                self.action_button(
                    "redo",
                    "Redo",
                    IconName::Redo2,
                    "Redo what was undone (Ctrl+Shift+Z)",
                    |view, cx| view.redo(cx),
                )
                .disabled(!can_redo),
            )
            .content(
                self.action_button(
                    "delete",
                    "Delete",
                    IconName::Trash,
                    "Delete the selection (Del)",
                    |view, cx| view.delete_polygon(cx),
                )
                .disabled(!has_selection || locked),
            )
            .content(self.save_button());

        div()
            .bg(rgb(colors::TOOLBAR))
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .flex_shrink_0()
            .h(px(HEIGHT_PX))
            .w_full()
            .flex()
            .items_center()
            .gap(px(2.))
            .px(px(8.))
            .child(menus::file_menu(&self.cell_view))
            .child(menus::about_button())
            .child(divider())
            .child(tools)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl_4()
                    .pr_2()
                    .truncate()
                    .text_right()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(title),
            )
    }
}
