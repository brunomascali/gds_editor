use gds::{Point, Rect};
use gpui_kit::{Bounds, Pixels, point, px};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub scale: f32,
    pub off_x: f32,
    pub off_y: f32,
    fit_scale: f32,
    min_x: i32,
    max_y: i32,
}

impl Viewport {
    pub fn fit(bounds: Bounds<Pixels>, extents: &Rect, padding: f32) -> Option<Self> {
        let ext_w = (extents.max.x - extents.min.x) as f32;
        let ext_h = (extents.max.y - extents.min.y) as f32;
        if ext_w <= 0. || ext_h <= 0. {
            return None;
        }

        let bw = bounds.size.width.as_f32();
        let bh = bounds.size.height.as_f32();
        let scale = (bw / ext_w).min(bh / ext_h) * padding;

        Some(Self {
            scale,
            fit_scale: scale,
            off_x: bounds.origin.x.as_f32() + (bw - ext_w * scale) / 2.,
            off_y: bounds.origin.y.as_f32() + (bh - ext_h * scale) / 2.,
            min_x: extents.min.x,
            max_y: extents.max.y,
        })
    }

    pub fn zoom_percent(&self) -> f32 {
        self.scale / self.fit_scale * 100.
    }

    pub fn cell_to_screen(&self, p: Point) -> gpui_kit::Point<Pixels> {
        point(
            px(self.off_x + (p.x - self.min_x) as f32 * self.scale),
            px(self.off_y + (self.max_y - p.y) as f32 * self.scale),
        )
    }

    pub fn zoom_at(&mut self, anchor: gpui_kit::Point<Pixels>, factor: f32) {
        let (ax, ay) = (anchor.x.as_f32(), anchor.y.as_f32());
        let cell_x = (ax - self.off_x) / self.scale;
        let cell_y = (ay - self.off_y) / self.scale;

        self.scale *= factor;
        self.off_x = ax - cell_x * self.scale;
        self.off_y = ay - cell_y * self.scale;
    }

    pub fn screen_to_cell(&self, p: gpui_kit::Point<Pixels>) -> Point {
        Point::new(
            self.min_x + ((p.x.as_f32() - self.off_x) / self.scale).round() as i32,
            self.max_y - ((p.y.as_f32() - self.off_y) / self.scale).round() as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::size;

    #[test]
    fn zoom_percent_is_relative_to_fit() {
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(800.), px(600.)),
        };
        let extents = Rect {
            min: Point::new(0, 0),
            max: Point::new(1000, 1000),
        };
        let mut vp = Viewport::fit(bounds, &extents, 0.9).unwrap();
        assert_eq!(vp.zoom_percent().round(), 100.);
        vp.zoom_at(bounds.center(), 1.25);
        assert_eq!(vp.zoom_percent().round(), 125.);
    }
}
