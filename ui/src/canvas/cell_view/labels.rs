use std::collections::HashSet;

use gds::Element;
use gpui_kit::{Context, Pixels, Point};

use crate::{
    canvas::{cell_view::CellView, label_editor::LabelEdit},
    rendering::{grid, labels},
};

impl CellView {
    pub fn rename_selected(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if self.is_locked() || name.is_empty() {
            return;
        }
        if let Some((index, _)) = self.selected_element(cx) {
            self.replace_shapes(cx, |cell| cell.rename_label(index, name));
        }
    }

    pub fn label_edit(&self) -> Option<&LabelEdit> {
        self.label_edit.as_ref()
    }

    pub fn type_label(&mut self, text: &str) {
        if let Some(edit) = &mut self.label_edit {
            edit.text = text.to_string();
        }
    }

    pub fn cancel_label(&mut self, cx: &mut Context<Self>) -> bool {
        let editing = self.label_edit.take().is_some();
        if editing {
            cx.notify();
        }
        editing
    }

    pub fn finish_label(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.label_edit.take() else {
            return;
        };
        cx.notify();
        let name = edit.text.trim().to_string();
        if self.is_locked() || name.is_empty() {
            return;
        }
        self.selected.clear();
        self.replace_shapes(cx, |cell| match edit.target {
            Some(index) => cell.rename_label(index, &name),
            None => {
                let label = labels::new_label(cell, edit.layer, name, edit.position);
                Some(cell.replace(vec![], vec![label]))
            }
        });
    }

    pub(super) fn edit_label(&mut self, cx: &mut Context<Self>, index: usize) {
        if self.is_locked() {
            return;
        }
        let Some(Element::Text(label)) = self.get_cell(cx).elements.get(index) else {
            return;
        };
        self.label_edit = Some(LabelEdit {
            target: Some(index),
            layer: label.layer,
            position: label.position,
            text: label.text.clone(),
        });
        self.selected = HashSet::from([index]);
        cx.notify();
    }

    pub(super) fn label_click(
        &mut self,
        cx: &mut Context<Self>,
        position: Point<Pixels>,
        point: gds::Point,
        step: i64,
    ) {
        if let Some(index) = self.label_at(cx, position) {
            return self.edit_label(cx, index);
        }
        let layer_below = || {
            let index = self.visible_boundary_at(cx, point)?;
            self.get_cell(cx).elements[index].layer()
        };
        let Some(layer) = self.active_layer.or_else(layer_below) else {
            return;
        };
        self.hidden_layers.remove(&layer);
        self.show_labels = true;
        self.selected.clear();
        self.label_edit = Some(LabelEdit {
            target: None,
            layer,
            position: grid::snap(point, step),
            text: String::new(),
        });
        cx.notify();
    }
}
