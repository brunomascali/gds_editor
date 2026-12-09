//! Left panel: cell selector, labels and layers.

use crate::app::paths::display_name;
use crate::scene::ShapeId;

use super::{Document, fill_from};

impl Document {
    fn cell_selector(&mut self, ui: &mut egui::Ui) {
        let mut chosen = self.scene.cell.clone();
        ui.horizontal(|ui| {
            ui.label("Cell");
            egui::ComboBox::from_id_salt("cell")
                .selected_text(&chosen)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    // Top cells first, then the rest in file order.
                    for name in &self.top_cells {
                        ui.selectable_value(&mut chosen, name.clone(), format!("{name}  (top)"));
                    }
                    for cell in &self.gds.library.cells {
                        if !self.top_cells.contains(&cell.name) {
                            ui.selectable_value(&mut chosen, cell.name.clone(), &cell.name);
                        }
                    }
                });
        });
        if chosen != self.scene.cell {
            self.set_cell(&chosen);
        }
    }

    /// Labels grouped by text type, laid out like the layer list: a checkbox
    /// and color per group, expanding to one checkbox per label. Clicking a
    /// label's text centers the view on it.
    fn label_panel(&mut self, ui: &mut egui::Ui) {
        if self.scene.labels.is_empty() {
            ui.weak("No labels in this cell");
            return;
        }
        ui.horizontal(|ui| {
            if ui.button("All").clicked() {
                self.label_styles.values_mut().for_each(|s| s.visible = true);
            }
            if ui.button("None").clicked() {
                self.label_styles.values_mut().for_each(|s| s.visible = false);
            }
        });
        ui.separator();

        let mut focus: Option<[f64; 2]> = None;
        for (text_type, indices) in &self.scene.label_groups {
            let style = self
                .label_styles
                .get_mut(text_type)
                .expect("sync_styles keeps one style per group");
            let id = self.id.with(("label group", *text_type));
            self.ui_state_ids.insert(id);

            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    ui.checkbox(&mut style.visible, "");
                    ui.color_edit_button_srgba(&mut style.color);
                    let shown = indices.iter().filter(|&&i| self.labels_visible[i]).count();
                    let total = indices.len();
                    ui.label(format!("texttype {text_type}"));
                    ui.weak(if shown == total {
                        format!("({total})")
                    } else {
                        format!("({shown} of {total})")
                    });
                })
                .body(|ui| {
                    ui.add_enabled_ui(style.visible, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button("Show all").clicked() {
                                indices.iter().for_each(|&i| self.labels_visible[i] = true);
                            }
                            if ui.small_button("Hide all").clicked() {
                                indices.iter().for_each(|&i| self.labels_visible[i] = false);
                            }
                        });

                        let row_height = ui.spacing().interact_size.y;
                        // Same id ScrollArea derives from `id_salt` on this ui.
                        self.ui_state_ids.insert(ui.make_persistent_id(id));
                        egui::ScrollArea::vertical()
                            .id_salt(id)
                            .max_height(240.0)
                            .show_rows(ui, row_height, indices.len(), |ui, rows| {
                                for &index in &indices[rows] {
                                    let label = &self.scene.labels[index];
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut self.labels_visible[index], "");
                                        if ui
                                            .selectable_label(false, &label.text)
                                            .on_hover_text("Center the view on this label")
                                            .clicked()
                                        {
                                            focus = Some(label.position);
                                        }
                                    });
                                }
                            });
                    });
                });
        }

        if let (Some(position), Some(cam)) = (focus, self.camera.as_mut()) {
            cam.center = position;
        }
    }

    /// Left panel: cell selector, then the collapsible Labels and Layers
    /// sections in one scroll area.
    pub(super) fn layer_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0); // keep the selector off the window's top edge
        self.cell_selector(ui);
        ui.separator();

        let scroll_salt = self.id.with("side panel");
        // Same id ScrollArea derives from `id_salt` on this ui.
        self.ui_state_ids.insert(ui.make_persistent_id(scroll_salt));
        egui::ScrollArea::vertical()
            .id_salt(scroll_salt)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.section(ui, "Labels", Self::label_panel);
                self.section(ui, "Layers", Self::layer_list);
            });
    }

    /// A collapsible section of the left panel, open by default.
    fn section(&mut self, ui: &mut egui::Ui, title: &str, add: fn(&mut Self, &mut egui::Ui)) {
        let salt = self.id.with(("section", title));
        // Same id CollapsingHeader derives from `id_salt` on this ui.
        self.ui_state_ids.insert(ui.make_persistent_id(salt));
        egui::CollapsingHeader::new(egui::RichText::new(title).heading())
            .id_salt(salt)
            .default_open(true)
            .show(ui, |ui| add(self, ui));
    }

    fn layer_list(&mut self, ui: &mut egui::Ui) {
        if let Some(palette) = &self.palette {
            ui.weak(format!("Colors: {}", display_name(&palette.path)))
                .on_hover_text(palette.path.display().to_string());
        }
        ui.horizontal(|ui| {
            if ui.button("All").clicked() {
                self.styles.values_mut().for_each(|s| s.visible = true);
            }
            if ui.button("None").clicked() {
                self.styles.values_mut().for_each(|s| s.visible = false);
            }
        });
        ui.separator();
        let um2 = (self.gds.library.db_unit / 1e-6).powi(2); // db units² → µm²
        let shift = ui.input(|i| i.modifiers.shift);
        // Selection changes are applied after the loop, which borrows self.styles.
        let mut clicked: Option<ShapeId> = None;

        for (key, style) in self.styles.iter_mut() {
            let geom = &self.scene.layers[key];
            let id = self.id.with(("layer", key.layer, key.datatype));
            self.ui_state_ids.insert(id);

            egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                false,
            )
            .show_header(ui, |ui| {
                ui.checkbox(&mut style.visible, "");
                if ui.color_edit_button_srgba(&mut style.outline).changed() {
                    style.fill = fill_from(style.outline);
                }
                let shown = style.shapes_visible.iter().filter(|v| **v).count();
                let total = style.shapes_visible.len();
                let numbers = format!("{} / {}", key.layer, key.datatype);
                match &style.name {
                    Some(name) => {
                        ui.label(name);
                        ui.weak(numbers);
                    }
                    None => {
                        ui.label(numbers);
                    }
                }
                ui.weak(if shown == total {
                    format!("({total})")
                } else {
                    format!("({shown} of {total})")
                });
            })
            .body(|ui| {
                ui.add_enabled_ui(style.visible, |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("Show all").clicked() {
                            style.shapes_visible.fill(true);
                        }
                        if ui.small_button("Hide all").clicked() {
                            style.shapes_visible.fill(false);
                        }
                    });

                    // Only the rows in view are laid out, so long layers stay cheap.
                    let row_height = ui.spacing().interact_size.y;
                    // Same id ScrollArea derives from `id_salt` on this ui.
                    self.ui_state_ids.insert(ui.make_persistent_id(id));
                    egui::ScrollArea::vertical()
                        .id_salt(id)
                        .max_height(240.0)
                        .show_rows(ui, row_height, geom.outlines.len(), |ui, rows| {
                            for index in rows {
                                let shape = ShapeId { key: *key, index };
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut style.shapes_visible[index], "");
                                    let label = format!(
                                        "#{index} · {} pts · {:.3} µm²",
                                        geom.outlines[index].len(),
                                        geom.areas[index] * um2,
                                    );
                                    let selected = self.selection.contains(&shape);
                                    if ui.selectable_label(selected, label).clicked() {
                                        clicked = Some(shape);
                                    }
                                });
                            }
                        });
                });
            });
        }

        if let Some(shape) = clicked {
            self.select(Some(shape), shift);
        }
    }
}
