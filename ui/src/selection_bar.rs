use std::{collections::HashSet, sync::Arc};

use gds::Cell;
use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    assets::IconName,
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{cell_view::CellView, colors};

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
        label: &'static str,
        icon: IconName,
        tooltip: &'static str,
        action: fn(&mut CellView, &mut Context<CellView>),
    ) -> Button {
        let cell_view = self.cell_view.clone();
        Button::new(id)
            .ghost()
            .small()
            .icon(icon)
            .label(label)
            .tooltip(tooltip)
            .on_click(move |_, window, cx| {
                cell_view.update(cx, |view, cx| {
                    view.focus(window, cx);
                    action(view, cx);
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
                                "Copy",
                                IconName::Copy,
                                "Copy the selection, then click where it goes (Esc cancels)",
                                |view, cx| view.copy_selection(cx),
                            )
                            .disabled(locked),
                        )
                        .child(
                            self.button(
                                "merge-selection",
                                "Merge",
                                IconName::SquaresUnite,
                                if self.can_merge {
                                    "Join the selected polygons that touch on the same layer"
                                } else {
                                    "Select polygons that touch on the same layer to join them"
                                },
                                |view, cx| view.merge_selection(cx),
                            )
                            .disabled(locked || !self.can_merge),
                        ),
                )
            })
    }
}
