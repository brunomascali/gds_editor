//! The drawing area: pan, zoom, selection and rendering of the scene.

use egui::{Color32, Key, Mesh, Sense, Stroke};

use crate::camera::Camera;

use super::{Document, labels::draw_labels};

const CLICK_TOLERANCE_PX: f64 = 4.0;

impl Document {
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, Color32::from_gray(15));

        let fit = ui.input(|i| i.key_pressed(Key::F));
        let cam = self
            .camera
            .get_or_insert_with(|| Camera::fit(self.scene.bbox, rect));
        if fit {
            *cam = Camera::fit(self.scene.bbox, rect);
        }

        if resp.dragged() {
            cam.pan(resp.drag_delta());
        }
        self.cursor_world = resp.hover_pos().map(|p| cam.screen_to_world(p, rect));
        if let Some(hover) = resp.hover_pos() {
            let (pinch, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta().y));
            let factor = pinch as f64 * (scroll as f64 / 200.0).exp();
            if factor != 1.0 {
                cam.zoom_at(factor, hover, rect);
            }
        }

        // `cam` borrows self.camera, so read what the click needs, then release it.
        let click = resp
            .clicked()
            .then(|| resp.interact_pointer_pos())
            .flatten()
            .map(|pos| {
                (
                    cam.screen_to_world(pos, rect),
                    CLICK_TOLERANCE_PX / cam.scale,
                )
            });
        if let Some((world, tolerance)) = click {
            let shift = ui.input(|i| i.modifiers.shift);
            self.on_click(world, tolerance, shift);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.selection.clear();
        }
        let cam = self.camera.as_ref().expect("camera set above");

        let painter = painter.with_clip_rect(rect);
        for (key, geom) in &self.scene.layers {
            let style = &self.styles[key];
            if !style.visible {
                continue;
            }

            let mut mesh = Mesh::default();
            mesh.reserve_vertices(geom.vertices.len());
            for v in &geom.vertices {
                mesh.colored_vertex(cam.world_to_screen(*v, rect), style.fill);
            }
            if style.shapes_visible.iter().all(|v| *v) {
                mesh.indices = geom.indices.clone();
            } else {
                for (range, _) in geom
                    .index_ranges
                    .iter()
                    .zip(&style.shapes_visible)
                    .filter(|(_, v)| **v)
                {
                    mesh.indices.extend_from_slice(&geom.indices[range.clone()]);
                }
            }
            painter.add(egui::Shape::mesh(mesh));

            let stroke = Stroke::new(1.0, style.outline);
            for (ring, _) in geom
                .outlines
                .iter()
                .zip(&style.shapes_visible)
                .filter(|(_, v)| **v)
            {
                let pts = ring.iter().map(|p| cam.world_to_screen(*p, rect)).collect();
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
        }

        let labels = (0..self.scene.labels.len())
            .filter(|&i| self.is_label_visible(i))
            .map(|i| {
                let label = &self.scene.labels[i];
                (label, self.label_styles[&label.text_type].color)
            });
        draw_labels(&painter, labels, cam, rect, self.gds.library.user_unit);

        // Selection on top of everything.
        let highlight = Stroke::new(2.5, Color32::WHITE);
        for id in &self.selection {
            let ring = &self.scene.layers[&id.key].outlines[id.index];
            let pts = ring.iter().map(|p| cam.world_to_screen(*p, rect)).collect();
            painter.add(egui::Shape::closed_line(pts, highlight));
        }
    }
}
