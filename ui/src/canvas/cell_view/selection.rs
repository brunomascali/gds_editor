use std::collections::{BTreeSet, HashSet};

use gds::{Element, Rect};
use gpui_kit::{App, Context, Pixels, Point};

use crate::canvas::cell_view::{CellView, mouse::is_drag};

impl CellView {
    pub(super) fn label_at(&self, cx: &App, position: Point<Pixels>) -> Option<usize> {
        let elements = &self.get_cell(cx).elements;
        self.label_areas
            .borrow()
            .iter()
            .rev()
            .filter(|(_, area)| area.contains(&position))
            .map(|&(index, _)| index)
            .find(|&index| matches!(elements.get(index), Some(Element::Text(_))))
    }

    pub(super) fn element_at(&self, cx: &App, position: Point<Pixels>) -> Option<usize> {
        self.label_at(cx, position).or_else(|| {
            let point = self.viewport.get()?.screen_to_cell(position);
            self.visible_boundary_at(cx, point)
        })
    }

    pub(super) fn visible_boundary_at(&self, cx: &App, point: gds::Point) -> Option<usize> {
        self.get_cell(cx)
            .smallest_boundary_at(point, |boundary| self.is_layer_visible(boundary.layer))
    }

    pub fn selected_element<'a>(&self, cx: &'a App) -> Option<(usize, &'a Element)> {
        if self.selected.len() != 1 {
            return None;
        }
        let index = *self.selected.iter().next()?;
        Some((index, self.get_cell(cx).elements.get(index)?))
    }

    pub fn selected_elements(&self, cx: &App) -> Vec<Element> {
        self.get_cell(cx)
            .shapes_and_labels(self.selected.iter().copied())
            .1
    }

    pub fn selected(&self) -> &HashSet<usize> {
        &self.selected
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    pub fn selected_layers(&self, cx: &App) -> BTreeSet<i16> {
        self.selected_elements(cx)
            .iter()
            .filter_map(Element::layer)
            .collect()
    }

    pub(super) fn drag_area(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let Some((press, viewport)) = self.press_position.zip(self.viewport.get()) else {
            return;
        };
        let end = viewport.screen_to_cell(position);
        if let Some(area) = &mut self.area_drag {
            area.1 = end;
        } else if is_drag(press, position) {
            self.area_drag = Some((viewport.screen_to_cell(press), end));
            self.hovered = None;
            cx.notify();
        }
    }

    pub fn selection_area(&self) -> Option<Rect> {
        let (a, b) = self.area_drag?;
        Some(Rect {
            min: gds::Point::new(a.x.min(b.x), a.y.min(b.y)),
            max: gds::Point::new(a.x.max(b.x), a.y.max(b.y)),
        })
    }

    pub(super) fn cancel_area_drag(&mut self) -> bool {
        if self.area_drag.take().is_none() {
            return false;
        }
        self.cancel_press();
        self.skip_click = true;
        true
    }

    pub(super) fn finish_area_drag(&mut self, cx: &mut Context<Self>, add: bool) {
        let area = self.selection_area();
        if !self.cancel_area_drag() {
            return;
        }
        let found: Vec<usize> = area
            .iter()
            .flat_map(|area| self.get_cell(cx).shapes_and_labels_inside(area))
            .filter(|(_, element)| self.show_labels || !matches!(element, Element::Text(_)))
            .filter(|(_, element)| element.layer().is_some_and(|l| self.is_layer_visible(l)))
            .map(|(index, _)| index)
            .collect();
        if !add {
            self.selected.clear();
        }
        self.selected.extend(found);
        cx.notify();
    }

    pub(super) fn toggle_selected(&mut self, index: Option<usize>) {
        if let Some(i) = index
            && !self.selected.remove(&i)
        {
            self.selected.insert(i);
        }
    }
}
