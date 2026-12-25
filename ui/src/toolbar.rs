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

use crate::{cell_view::CellView, colors, menubar};

pub const HEIGHT_PX: f32 = 40.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Draw,
    Label,
    Ruler,
    Net,
}

impl Tool {
    pub fn places_points(self) -> bool {
        matches!(self, Self::Draw | Self::Label | Self::Ruler | Self::Net)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    #[default]
    Draw,
    Merge,
    Erase,
}

impl DrawMode {
    const ALL: [Self; 3] = [Self::Draw, Self::Merge, Self::Erase];

    fn icon(self) -> IconName {
        match self {
            Self::Draw => IconName::VectorPolygon,
            Self::Merge => IconName::SquaresUnite,
            Self::Erase => IconName::Eraser,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Draw => "Draw",
            Self::Merge => "Merge",
            Self::Erase => "Erase",
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Self::Draw => {
                "Draw a rectangle on the selected layer: click two opposite corners (Shift for a square, Esc cancels)"
            }
            Self::Merge => {
                "Join a rectangle with the polygons it touches on the selected layer: click two opposite corners (Shift for a square, Esc cancels)"
            }
            Self::Erase => {
                "Cut a rectangle out of the selected layer: click two opposite corners (Shift for a square, Esc cancels)"
            }
        }
    }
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

        toolbar_button("save", "Save", IconName::Save)
            .tooltip("Save the file (Ctrl+S)")
            .on_click(move |_, window, cx| menubar::save(&cell_view, window, cx))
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

        div()
            .bg(rgb(colors::TOOLBAR))
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .flex_shrink_0()
            .h(px(HEIGHT_PX))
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
                        "Click a polygon or drag a box around several (Shift adds), then drag an edge to resize",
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
                    ).disabled(locked))
                    .child(self.draw_button(cx).disabled(locked))
                    .child(self.tool_button(
                        "tool-label",
                        "Label",
                        IconName::Type,
                        "Click where a new label goes, or click a label to rename it (Enter confirms, Esc cancels)",
                        Tool::Label,
                        cx,
                    ).disabled(locked))
                    .child(self.tool_button(
                        "tool-ruler",
                        "Ruler",
                        IconName::Ruler,
                        "Measure between two clicks (Shift for a straight line, Esc removes all rulers)",
                        Tool::Ruler,
                        cx,
                    ))
                    .child(self.tool_button(
                        "tool-net",
                        "Net",
                        IconName::Waypoints,
                        "Click a wire to light up everything connected to it (click again for the one below, Esc clears)",
                        Tool::Net,
                        cx,
                    ))
                    .content(divider())
                    .child(
                        self.action_button(
                            "undo",
                            "Undo",
                            IconName::Undo2,
                            "Undo the last edit or measurement (Ctrl+Z)",
                            |view, cx| view.undo(cx),
                        )
                        .disabled(!can_undo),
                    )
                    .child(
                        self.action_button(
                            "redo",
                            "Redo",
                            IconName::Redo2,
                            "Repeat what was undone (Ctrl+Shift+Z)",
                            |view, cx| view.redo(cx),
                        )
                        .disabled(!can_redo),
                    )
                    .child(
                        self.action_button(
                            "delete",
                            "Delete",
                            IconName::Trash,
                            "Delete the selection (Del)",
                            |view, cx| view.delete_polygon(cx),
                        )
                        .disabled(!has_selection || locked),
                    )
                    .content(divider())
                    .child(self.save_button()),
            )
    }
}
