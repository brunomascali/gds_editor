//! Drawing of text labels on the canvas.

use egui::{Color32, Stroke};

use crate::{camera::Camera, scene::Label};

/// Label size when the file gives no usable size (no MAG, or no units).
const LABEL_FONT_SIZE: f32 = 13.0;
/// Labels never get smaller than this on screen, so they stay readable zoomed out…
const MIN_LABEL_PX: f32 = 10.0;
/// …nor larger than this, so zooming far in doesn't lay out giant text.
const MAX_LABEL_PX: f32 = 400.0;

/// On-screen text height of a label. MAG is the text height in user units;
/// `user_unit` (from UNITS) is one database unit expressed in user units, so
/// the height in database units is `magnification / user_unit`, and `scale`
/// (screen points per database unit) turns that into points.
fn label_size_px(magnification: f64, user_unit: f64, scale: f64) -> f32 {
    if magnification > 0.0 && user_unit > 0.0 {
        let px = (magnification / user_unit * scale) as f32;
        px.clamp(MIN_LABEL_PX, MAX_LABEL_PX)
    } else {
        LABEL_FONT_SIZE
    }
}

/// Text labels are drawn at their real size (see `label_size_px`), so they
/// zoom with the geometry. The anchor is marked with a small cross; the text
/// sits to its upper right.
pub(super) fn draw_labels<'a>(
    painter: &egui::Painter,
    labels: impl Iterator<Item = (&'a Label, Color32)>,
    cam: &Camera,
    rect: egui::Rect,
    user_unit: f64,
) {
    let shadow = Color32::from_black_alpha(200);

    for (label, text_color) in labels {
        let marker = Stroke::new(1.0, text_color);
        let p = [label.position[0] as f32, label.position[1] as f32];
        let anchor = cam.world_to_screen(p, rect);
        let size = label_size_px(label.magnification, user_unit, cam.scale);
        // Skip labels whose anchor is so far outside the canvas that even
        // long text at this size couldn't reach into it.
        if !rect.expand(200.0 + 30.0 * size).contains(anchor) {
            continue;
        }
        let font = egui::FontId::proportional(size);

        let r = 3.0;
        painter.line_segment([anchor - egui::vec2(r, 0.0), anchor + egui::vec2(r, 0.0)], marker);
        painter.line_segment([anchor - egui::vec2(0.0, r), anchor + egui::vec2(0.0, r)], marker);

        // 1 px dark shadow keeps the text readable on any layer color.
        let text_pos = anchor + egui::vec2(4.0, -2.0);
        let align = egui::Align2::LEFT_BOTTOM;
        painter.text(text_pos + egui::vec2(1.0, 1.0), align, &label.text, font.clone(), shadow);
        painter.text(text_pos, align, &label.text, font.clone(), text_color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_size_follows_magnification_and_zoom() {
        // AND2_X1.gds: 1 db unit = 1e-4 user units (µm), pin labels MAG 0.2 µm
        // = 2000 db units tall.
        let user_unit = 1e-4;
        assert_eq!(label_size_px(0.2, user_unit, 0.01), 20.0); // 2000 × 0.01
        assert_eq!(label_size_px(0.1, user_unit, 0.01), 10.0); // half the MAG, half the size
        assert_eq!(label_size_px(0.2, user_unit, 0.02), 40.0); // zoom in 2×, twice as big
        // clamped when zoomed far out / in
        assert_eq!(label_size_px(0.2, user_unit, 0.0001), MIN_LABEL_PX);
        assert_eq!(label_size_px(0.2, user_unit, 100.0), MAX_LABEL_PX);
        // no usable size information: fixed default
        assert_eq!(label_size_px(0.0, user_unit, 0.01), LABEL_FONT_SIZE);
        assert_eq!(label_size_px(0.2, 0.0, 0.01), LABEL_FONT_SIZE);
    }
}
