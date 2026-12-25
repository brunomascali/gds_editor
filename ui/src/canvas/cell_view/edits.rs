use gds::{Element, Rect, Replacement, Turn};
use gpui_kit::{App, Context};

use crate::{
    canvas::cell_view::CellView,
    editing::{action::Action, clipboard, placement::Carried},
    rendering::grid,
};

impl CellView {
    pub fn delete_polygon(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() || self.selected.is_empty() {
            return;
        }
        self.carried = None;
        self.move_anchor = None;
        let indices: Vec<usize> = self.selected.drain().collect();
        self.replace_shapes(cx, |cell| {
            Some(cell.replace(indices, Vec::<Element>::new()))
        });
    }

    pub fn copy_to_clipboard(&self, cx: &mut App) {
        if !self.selected.is_empty() {
            clipboard::copy(self.selected_elements(cx), self.db_unit(cx), cx);
        }
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        self.copy_to_clipboard(cx);
        self.paste(cx);
    }

    pub fn paste(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let Some(carried) = Carried::by_the_middle(clipboard::contents(self.db_unit(cx), cx))
        else {
            return;
        };
        for layer in carried.elements.iter().filter_map(Element::layer) {
            self.hidden_layers.remove(&layer);
        }
        self.cancel_edge_drag();
        self.cancel_area_drag();
        self.carried = Some(carried);
        self.move_anchor = None;
        self.draw_anchor = None;
        self.ruler_anchor = None;
        self.hovered = None;
        self.grip = None;
        cx.notify();
    }

    pub(super) fn place_carried(
        &mut self,
        cx: &mut Context<Self>,
        carried: Carried,
        position: gds::Point,
        step: i64,
    ) {
        cx.notify();
        let copies = carried.moved(position, step);
        let existing = &self.get_cell(cx).elements;
        if copies.iter().all(|copy| existing.contains(copy)) {
            return;
        }
        self.selected.clear();
        self.replace_shapes(cx, |cell| Some(cell.replace(vec![], copies)));
    }

    pub fn merge_selection(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let selected = self.selected.clone();
        self.replace_shapes(cx, |cell| cell.merge_boundaries(selected));
    }

    pub fn turn_selection(&mut self, turn: Turn, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let selected = self.selected.clone();
        let step = grid::snap_step(self.db_unit(cx)) as i32;
        self.replace_shapes(cx, |cell| cell.turn(selected, turn, step));
    }

    pub fn move_selection_to_layer(&mut self, layer: i16, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        self.hidden_layers.remove(&layer);
        let selected = self.selected.clone();
        self.replace_shapes(cx, |cell| cell.change_layer(selected, layer));
        cx.notify();
    }

    pub(super) fn move_elements(
        &mut self,
        cx: &mut Context<Self>,
        indices: Vec<usize>,
        offset: gds::Point,
    ) {
        if offset == gds::Point::default() || indices.is_empty() {
            return;
        }
        let action = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            cx.notify();
            Some(Action::Move { indices, offset }.apply(cell))
        });
        if let Some(action) = action {
            self.record(action);
        }
        cx.notify();
    }

    pub fn set_position(&mut self, x: Option<i32>, y: Option<i32>, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let step = grid::snap_step(self.db_unit(cx));
        let Some((index, element)) = self.selected_element(cx) else {
            return;
        };
        let Some(Rect { min, .. }) = Rect::around(element.points().iter().copied()) else {
            return;
        };
        let typed = grid::snap(gds::Point::new(x.unwrap_or(0), y.unwrap_or(0)), step);
        let along = |typed: i32, is_typed: bool, from: i32| {
            if is_typed {
                typed.checked_sub(from)
            } else {
                Some(0)
            }
        };
        let offset = along(typed.x, x.is_some(), min.x)
            .zip(along(typed.y, y.is_some(), min.y))
            .map(|(x, y)| gds::Point::new(x, y))
            .filter(|offset| {
                element.points().iter().all(|p| {
                    p.x.checked_add(offset.x).is_some() && p.y.checked_add(offset.y).is_some()
                })
            });
        if let Some(offset) = offset {
            self.move_elements(cx, vec![index], offset);
        }
    }

    pub fn set_size(&mut self, width: Option<i32>, height: Option<i32>, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let step = grid::snap_step(self.db_unit(cx));
        let Some((index, element)) = self.selected_element(cx) else {
            return;
        };
        let Some(Rect { min, max }) = Rect::around(element.points().iter().copied()) else {
            return;
        };
        let typed = |length: i32| grid::snap(gds::Point::new(length, 0), step).x;
        let width = width.map_or(max.x.saturating_sub(min.x), typed);
        let height = height.map_or(max.y.saturating_sub(min.y), typed);
        self.replace_shapes(cx, |cell| cell.resize(index, width, height));
    }

    pub(super) fn replace_shapes(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut gds::Cell) -> Option<Replacement>,
    ) {
        let edited = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            let replacement = edit(cell)?;
            cx.notify();
            Some((replacement, cell.elements.len()))
        });
        let Some((replacement, count)) = edited else {
            return;
        };
        let mut removed = replacement.indices.clone();
        removed.sort_unstable();
        self.hovered = None;
        self.selected = self
            .selected
            .iter()
            .filter_map(|i| Some(i - removed.binary_search(i).err()?))
            .chain(count - replacement.added..count)
            .collect();
        self.record(Action::Restore(replacement));
        cx.notify();
    }
}
