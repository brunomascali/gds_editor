use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use gds::{Cell, Turn};
use gpui_kit::{
    App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    assets::IconName,
    component::{
        Disableable, Side, Sizable,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    panels::{rightmenu::layer_list::swatch, toolbar::divider},
    theme::{colors, layers},
};

const LAYER_MENU_HEIGHT_PX: f32 = 360.;

pub struct SelectionBar {
    cell_view: Entity<CellView>,
    checked: Option<(Arc<Cell>, HashSet<usize>)>,
    can_merge: bool,
}

impl SelectionBar {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |this, _, cx| {
            this.check_merge(cx);
            cx.notify();
        })
        .detach();
        Self {
            cell_view,
            checked: None,
            can_merge: false,
        }
    }

    fn check_merge(&mut self, cx: &Context<Self>) {
        let cell_view = self.cell_view.read(cx);
        let (cell, selected) = (cell_view.expanded_cell(), cell_view.selected());
        let unchanged = self
            .checked
            .as_ref()
            .is_some_and(|(checked, indices)| Arc::ptr_eq(checked, cell) && indices == selected);
        if !unchanged {
            self.can_merge = cell.can_merge(selected.iter().copied());
            self.checked = Some((cell.clone(), selected.clone()));
        }
    }

    fn button(
        &self,
        id: &'static str,
        icon: IconName,
        tooltip: &'static str,
        action: fn(&mut CellView, &mut Context<CellView>),
    ) -> Button {
        let cell_view = self.cell_view.clone();
        Button::new(id)
            .ghost()
            .small()
            .icon(icon)
            .tooltip(tooltip)
            .on_click(move |_, window, cx| {
                cell_view.update(cx, |view, cx| {
                    view.focus(window, cx);
                    action(view, cx);
                })
            })
    }
}

impl SelectionBar {
    fn layer_button(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let cell_view = self.cell_view.read(cx);
        let current = cell_view.selected_layers(cx);
        let options: BTreeSet<i16> = layers::known()
            .chain(cell_view.expanded_cell().layers())
            .collect();
        let locked = cell_view.is_locked();
        let cell_view = self.cell_view.clone();

        Button::new("change-layer")
            .ghost()
            .small()
            .icon(IconName::Layers)
            .label("Layer")
            .dropdown_caret(true)
            .tooltip("Move the selection to another layer")
            .disabled(locked)
            .dropdown_menu(move |menu, _, _| {
                let menu = menu
                    .check_side(Side::Right)
                    .scrollable(true)
                    .max_h(px(LAYER_MENU_HEIGHT_PX));
                options.iter().fold(menu, |menu, &layer| {
                    let cell_view = cell_view.clone();
                    let row = move |_: &mut Window, _: &mut App| {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(swatch(layer))
                            .child(layers::name(layer))
                    };
                    menu.item(
                        PopupMenuItem::element(row)
                            .accessibility_label(layers::name(layer))
                            .checked(current.contains(&layer))
                            .on_click(move |_, window, cx| {
                                cell_view.update(cx, |view, cx| {
                                    view.focus(window, cx);
                                    view.move_selection_to_layer(layer, cx);
                                })
                            }),
                    )
                })
            })
    }
}

impl Render for SelectionBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let locked = cell_view.is_locked();
        let visible = cell_view.selected_count() > 0 && !cell_view.is_placing();

        div()
            .absolute()
            .top(px(12.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .when(visible, |layer| {
                layer.child(
                    div()
                        .id("selection-bar")
                        .occlude()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .p(px(4.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgb(colors::BORDER))
                        .bg(rgb(colors::TOOLBAR))
                        .child(
                            self.button(
                                "copy-selection",
                                IconName::Copy,
                                "Copy the selection, then click where it goes (Ctrl+C, Ctrl+V)",
                                |view, cx| view.copy_selection(cx),
                            )
                            .label("Copy")
                            .disabled(locked),
                        )
                        .child(divider())
                        .child(
                            self.button(
                                "rotate-selection",
                                IconName::RotateCw,
                                "Rotate 90° clockwise",
                                |view, cx| view.turn_selection(Turn::Clockwise, cx),
                            )
                            .disabled(locked),
                        )
                        .child(
                            self.button(
                                "mirror-left-right",
                                IconName::FlipHorizontal2,
                                "Mirror left to right",
                                |view, cx| view.turn_selection(Turn::LeftToRight, cx),
                            )
                            .disabled(locked),
                        )
                        .child(
                            self.button(
                                "mirror-top-bottom",
                                IconName::FlipVertical2,
                                "Mirror top to bottom",
                                |view, cx| view.turn_selection(Turn::TopToBottom, cx),
                            )
                            .disabled(locked),
                        )
                        .child(divider())
                        .child(
                            self.button(
                                "merge-selection",
                                IconName::SquaresUnite,
                                if self.can_merge {
                                    "Join the selected polygons that touch on the same layer"
                                } else {
                                    "Select polygons that touch on the same layer to join them"
                                },
                                |view, cx| view.merge_selection(cx),
                            )
                            .label("Merge")
                            .disabled(locked || !self.can_merge),
                        )
                        .child(self.layer_button(cx))
                        .child(divider())
                        .child(
                            self.button(
                                "delete-selection",
                                IconName::Trash,
                                "Delete the selection (Del)",
                                |view, cx| view.delete_polygon(cx),
                            )
                            .disabled(locked),
                        ),
                )
            })
    }
}
