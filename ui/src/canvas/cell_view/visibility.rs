use std::collections::HashSet;

use gds::Element;
use gpui_kit::{App, Context};

use crate::{canvas::cell_view::CellView, theme::layers};

impl CellView {
    pub fn is_layer_visible(&self, layer: i16) -> bool {
        !self.hidden_layers.contains(&layer)
    }

    pub fn active_layer(&self) -> Option<i16> {
        self.active_layer
    }

    pub fn is_layer_active(&self, layer: i16) -> bool {
        self.active_layer == Some(layer)
    }

    pub fn set_active_layer(&mut self, layer: i16, cx: &mut Context<Self>) {
        self.active_layer = Some(layer);
        cx.notify();
    }

    pub fn is_layer_highlighted(&self, layer: i16) -> bool {
        self.highlighted_layers.contains(&layer)
    }

    pub fn toggle_layer_highlight(&mut self, layer: i16, cx: &mut Context<Self>) {
        if !self.highlighted_layers.remove(&layer) {
            self.highlighted_layers.insert(layer);
        }
        cx.notify();
    }

    pub fn toggle_layer(&mut self, layer: i16, cx: &mut Context<Self>) {
        if !self.hidden_layers.remove(&layer) {
            self.hidden_layers.insert(layer);
            self.deselect_layer(layer, cx);
        }
        cx.notify();
    }

    pub fn all_layers_visible(&self) -> bool {
        self.expanded
            .cell
            .layers()
            .into_iter()
            .filter(|layer| !layers::HIDDEN_BY_DEFAULT.contains(layer))
            .all(|layer| self.is_layer_visible(layer))
    }

    pub fn toggle_all_layers(&mut self, cx: &mut Context<Self>) {
        if self.all_layers_visible() {
            let layers = self.expanded.cell.layers();
            self.hidden_layers.extend(layers);
            self.selected.clear();
            self.hovered = None;
            self.grip = None;
            self.move_anchor = None;
        } else {
            self.hidden_layers = HashSet::from(layers::HIDDEN_BY_DEFAULT);
        }
        cx.notify();
    }

    pub fn labels_visible(&self) -> bool {
        self.show_labels
    }

    pub fn toggle_labels(&mut self, cx: &mut Context<Self>) {
        self.show_labels = !self.show_labels;
        if !self.show_labels {
            let elements = &self
                .library
                .read(cx)
                .cell(&self.current_cell)
                .unwrap()
                .elements;
            self.selected
                .retain(|&i| !matches!(elements.get(i), Some(Element::Text(_))));
            self.hovered = None;
        }
        cx.notify();
    }

    fn deselect_layer(&mut self, layer: i16, cx: &App) {
        let mut selected = std::mem::take(&mut self.selected);
        let elements = &self.get_cell(cx).elements;
        selected.retain(|&i| elements[i].layer() != Some(layer));
        self.selected = selected;
        self.hovered = None;
        self.grip = None;
        if self.selected.is_empty() {
            self.move_anchor = None;
        }
    }
}
