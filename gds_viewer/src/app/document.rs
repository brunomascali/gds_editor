mod canvas;
mod labels;
mod side_panel;
mod status_bar;
mod style;

use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use egui::Id;
use gdsii::gds::GDSII;

use crate::{
    camera::Camera,
    lyp::{LayerPalette, LayerProps},
    scene::{LayerKey, Scene, ShapeId, top_cells},
};

pub use style::{LabelGroupStyle, LayerStyle};
pub(crate) use style::fill_from;

/// One open GDSII file and its view state.
pub struct Document {
    /// Unique per tab; salts this document's widget ids so tabs don't share
    /// collapsed/scrolled state.
    pub(super) id: Id,
    /// Every egui id this document stored widget state under, so it can be
    /// removed from egui's memory when the tab is closed.
    pub(super) ui_state_ids: HashSet<Id>,
    gds: GDSII,
    pub(super) file_name: String,
    /// `canonical()` form of the file's path: identifies the file, so it isn't
    /// opened twice.
    pub(super) path: PathBuf,
    scene: Scene,
    pub(super) styles: BTreeMap<LayerKey, LayerStyle>,
    camera: Option<Camera>,
    cursor_world: Option<[f64; 2]>,
    selection: Vec<ShapeId>,
    label_styles: BTreeMap<i16, LabelGroupStyle>,
    /// One flag per label (parallel to `scene.labels`).
    labels_visible: Vec<bool>,
    /// Cells no SREF refers to; listed first in the cell selector.
    top_cells: Vec<String>,
    /// Layer names and colors from a `.lyp` file, if one is loaded.
    palette: Option<Arc<LayerPalette>>,
}

impl Document {
    pub fn new(gds: GDSII, file_name: String, id: Id) -> Self {
        let top_cells = top_cells(&gds.library);
        // Fall back to the first cell if every cell is referenced (cyclic file).
        let first = top_cells
            .first()
            .or(gds.library.cells.first().map(|c| &c.name))
            .cloned()
            .unwrap_or_default();
        let mut app = Self {
            id,
            ui_state_ids: HashSet::new(),
            scene: Scene::build(&gds.library, &first),
            gds,
            path: PathBuf::from(&file_name),
            file_name,
            styles: BTreeMap::new(),
            camera: None,
            cursor_world: None,
            selection: vec![],
            label_styles: BTreeMap::new(),
            labels_visible: vec![],
            top_cells,
            palette: None,
        };
        app.sync_styles();
        app
    }

    /// Removes the widget state egui stored for this document (collapsing
    /// headers and scroll positions in the layer panel).
    pub(super) fn forget_ui_state(&self, ctx: &egui::Context) {
        for &id in &self.ui_state_ids {
            if let Some(state) = egui::collapsing_header::CollapsingState::load(ctx, id) {
                state.remove(ctx);
            }
            ctx.data_mut(|d| d.remove::<egui::scroll_area::State>(id));
        }
    }

    /// Renders `cell` instead of the current one.
    fn set_cell(&mut self, cell: &str) {
        self.scene = Scene::build(&self.gds.library, cell);
        self.sync_styles();
        self.selection.clear(); // ShapeIds point into the old scene
        self.camera = None; // fit the new cell on the next frame
    }

    /// Makes `styles` match the scene's layers. Layer color and visibility are
    /// kept across cell changes; per-polygon visibility starts over, because
    /// the polygons are different.
    fn sync_styles(&mut self) {
        let mut old = std::mem::take(&mut self.styles);
        for (key, geom) in &self.scene.layers {
            let n = geom.outlines.len();
            let style = match old.remove(key) {
                Some(mut s) => {
                    s.shapes_visible = vec![true; n];
                    s
                }
                None => LayerStyle::new(*key, n, self.layer_props(*key)),
            };
            self.styles.insert(*key, style);
        }

        let mut old = std::mem::take(&mut self.label_styles);
        for &text_type in self.scene.label_groups.keys() {
            let style = old
                .remove(&text_type)
                .unwrap_or_else(|| LabelGroupStyle::default_for(text_type));
            self.label_styles.insert(text_type, style);
        }
        self.labels_visible = vec![true; self.scene.labels.len()];
    }

    /// The `.lyp` entry for `key`, if a palette is loaded and lists it.
    fn layer_props(&self, key: LayerKey) -> Option<&LayerProps> {
        self.palette.as_ref()?.layers.get(&key)
    }

    /// Recolors every layer from `palette` (`None`: built-in colors).
    pub(super) fn set_palette(&mut self, palette: Option<Arc<LayerPalette>>) {
        self.palette = palette;
        let palette = self.palette.as_deref();
        for (key, style) in &mut self.styles {
            style.apply(*key, palette.and_then(|p| p.layers.get(key)));
        }
    }

    /// "metal1 (11 / 0)", or "11 / 0" for a layer without a name.
    pub(super) fn layer_text(&self, key: LayerKey) -> String {
        match self.styles.get(&key).and_then(|s| s.name.as_deref()) {
            Some(name) => format!("{name} ({} / {})", key.layer, key.datatype),
            None => format!("{} / {}", key.layer, key.datatype),
        }
    }

    fn on_click(&mut self, world: [f64; 2], tolerance: f64, add: bool) {
        let hit = self
            .scene
            .hit_test(world, tolerance, |id| self.is_visible(id));
        self.select(hit, add);
    }

    /// `add` (shift) toggles `hit` in the selection instead of replacing it.
    fn select(&mut self, hit: Option<ShapeId>, add: bool) {
        match (hit, add) {
            (Some(id), true) => {
                if let Some(i) = self.selection.iter().position(|s| *s == id) {
                    self.selection.remove(i);
                } else {
                    self.selection.push(id);
                }
            }
            (Some(id), false) => self.selection = vec![id],
            (None, false) => self.selection.clear(),
            (None, true) => {}
        }
    }

    fn is_visible(&self, id: ShapeId) -> bool {
        let style = &self.styles[&id.key];
        style.visible && style.shapes_visible[id.index]
    }

    fn is_label_visible(&self, index: usize) -> bool {
        let group = &self.label_styles[&self.scene.labels[index].text_type];
        group.visible && self.labels_visible[index]
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("layers")
            .resizable(true)
            .show(ui, |ui| self.layer_panel(ui));
        // Hidden shapes can't stay selected.
        let selection = std::mem::take(&mut self.selection);
        self.selection = selection.into_iter().filter(|id| self.is_visible(*id)).collect();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.canvas(ui));
    }
}

#[cfg(test)]
mod tests {
    use egui::Color32;

    use super::*;

    /// Cell "top" with labels of text types 0 and 63, placing cell "sub"
    /// which has one more label of type 0.
    fn labelled_doc() -> Document {
        use gdsii::{
            cell::GDSIICell,
            element::{GDSIIElement, GDSIISRef, GDSIIText},
        };
        let text = |text: &str, text_type| {
            GDSIIElement::Text(GDSIIText {
                text: text.into(),
                position: (0, 0),
                text_type,
                magnification: 1.0,
            })
        };
        let mut gds = GDSII::new();
        gds.library.cells.push(GDSIICell {
            name: "sub".into(),
            elements: vec![text("IN", 0)],
        });
        gds.library.cells.push(GDSIICell {
            name: "top".into(),
            elements: vec![
                text("VDD", 0),
                text("note", 63),
                GDSIIElement::SRef(GDSIISRef { cell: "sub".into(), position: (5, 5) }),
            ],
        });
        Document::new(gds, "test".into(), Id::unique("labelled_doc"))
    }

    #[test]
    fn labels_are_grouped_by_text_type_with_visibility() {
        let mut doc = labelled_doc();
        assert_eq!(doc.scene.cell, "top");
        fn texts(doc: &Document) -> Vec<&str> {
            (0..doc.scene.labels.len())
                .filter(|&i| doc.is_label_visible(i))
                .map(|i| doc.scene.labels[i].text.as_str())
                .collect()
        }
        fn group(doc: &Document, t: i16) -> Vec<&str> {
            doc.scene.label_groups[&t].iter().map(|&i| doc.scene.labels[i].text.as_str()).collect()
        }
        assert_eq!(group(&doc, 0), ["VDD", "IN"]);
        assert_eq!(group(&doc, 63), ["note"]);
        assert_eq!(texts(&doc), ["VDD", "note", "IN"]);

        // hide one label
        let vdd = doc.scene.labels.iter().position(|l| l.text == "VDD").unwrap();
        doc.labels_visible[vdd] = false;
        assert_eq!(texts(&doc), ["note", "IN"]);

        // hide a whole group: its labels go, the per-label flags are kept
        doc.label_styles.get_mut(&63).unwrap().visible = false;
        assert_eq!(texts(&doc), ["IN"]);
        doc.label_styles.get_mut(&63).unwrap().visible = true;
        assert_eq!(texts(&doc), ["note", "IN"]);

        // switching cell keeps group settings but resets per-label flags
        doc.label_styles.get_mut(&0).unwrap().color = Color32::RED;
        doc.set_cell("sub");
        assert_eq!(texts(&doc), ["IN"]);
        assert_eq!(doc.label_styles[&0].color, Color32::RED);
        assert!(!doc.label_styles.contains_key(&63), "no type-63 labels in sub");
        doc.set_cell("top");
        assert_eq!(texts(&doc), ["VDD", "note", "IN"]);
    }
}
