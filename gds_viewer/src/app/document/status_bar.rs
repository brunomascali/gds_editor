use super::Document;

impl Document {
    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(&self.file_name);
            ui.separator();
            ui.label(format!("cell: {}", self.scene.cell));
            ui.separator();
            if let Some(p) = self.cursor_world {
                // db units → µm
                let um = self.gds.library.db_unit / 1e-6;
                ui.label(format!("x {:.3} µm  y {:.3} µm", p[0] * um, p[1] * um));
            }
            match self.selection.as_slice() {
                [] => {}
                [id] => {
                    let n = self.scene.layers[&id.key].outlines[id.index].len();
                    ui.separator();
                    ui.label(format!("selected: layer {} · {n} vertices", self.layer_text(id.key)));
                }
                many => {
                    ui.separator();
                    ui.label(format!("selected: {} shapes", many.len()));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label("drag: pan · scroll: zoom · F: fit · click: select · Esc: deselect");
            });
        });
    }
}
