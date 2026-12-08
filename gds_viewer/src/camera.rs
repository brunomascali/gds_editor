use egui::{Pos2, Rect};

use crate::scene::BBox;

pub struct Camera {
    pub center: [f64; 2],
    pub scale: f64,
}

impl Camera {
    pub fn fit(bbox: BBox, canvas: Rect) -> Self {
        if !bbox.is_valid() {
            return Self {
                center: [0.0, 0.0],
                scale: 1.0,
            };
        }
        let w = (bbox.max[0] - bbox.min[0]).max(1.0);
        let h = (bbox.max[1] - bbox.min[1]).max(1.0);
        let scale = 0.95 * (canvas.width() as f64 / w).min(canvas.height() as f64 / h);
        Self {
            center: [
                (bbox.min[0] + bbox.max[0]) / 2.0,
                (bbox.min[1] + bbox.max[1]) / 2.0,
            ],
            scale,
        }
    }

    pub fn world_to_screen(&self, p: [f32; 2], canvas: Rect) -> Pos2 {
        let c = canvas.center();
        Pos2::new(
            c.x + ((p[0] as f64 - self.center[0]) * self.scale) as f32,
            c.y - ((p[1] as f64 - self.center[1]) * self.scale) as f32,
        )
    }

    pub fn screen_to_world(&self, s: Pos2, canvas: Rect) -> [f64; 2] {
        let c = canvas.center();
        [
            self.center[0] + (s.x - c.x) as f64 / self.scale,
            self.center[1] - (s.y - c.y) as f64 / self.scale,
        ]
    }

    pub fn pan(&mut self, delta: egui::Vec2) {
        self.center[0] -= delta.x as f64 / self.scale;
        self.center[1] += delta.y as f64 / self.scale;
    }

    pub fn zoom_at(&mut self, factor: f64, anchor: Pos2, canvas: Rect) {
        let before = self.screen_to_world(anchor, canvas);
        self.scale *= factor;
        let after = self.screen_to_world(anchor, canvas);
        self.center[0] += before[0] - after[0];
        self.center[1] += before[1] - after[1];
    }
}
