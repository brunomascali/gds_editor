use gds::{Point, Rect};
use gpui_kit::{Bounds, Pixels, point, px};

const LOOK_MARGIN: f32 = 4.;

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

    pub fn cover(bounds: Bounds<Pixels>, extents: &Rect) -> Option<Self> {
        let mut viewport = Self::fit(bounds, extents, 1.)?;
        let gap = |origin: Pixels, offset: f32, size: Pixels| {
            let size = size.as_f32();
            size / (size - 2. * (offset - origin.as_f32()))
        };
        let factor = gap(bounds.origin.x, viewport.off_x, bounds.size.width).max(gap(
            bounds.origin.y,
            viewport.off_y,
            bounds.size.height,
        ));
        viewport.zoom_at(bounds.center(), factor);
        Some(viewport)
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

    pub fn look_at(&mut self, bounds: Bounds<Pixels>, area: &Rect, min_size: f32) {
        let width = area.max.x as f32 - area.min.x as f32;
        let height = area.max.y as f32 - area.min.y as f32;
        let shown = (width.max(height) * LOOK_MARGIN).max(min_size).max(1.);
        let side = bounds.size.width.min(bounds.size.height).as_f32();
        let center = bounds.center();

        self.scale = side / shown;
        self.off_x =
            center.x.as_f32() - (area.min.x as f32 + width / 2. - self.min_x as f32) * self.scale;
        self.off_y =
            center.y.as_f32() - (self.max_y as f32 - area.min.y as f32 - height / 2.) * self.scale;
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

    #[test]
    fn covering_leaves_no_empty_border() {
        let bounds = Bounds {
            origin: point(px(100.), px(50.)),
            size: size(px(800.), px(600.)),
        };
        let extents = Rect {
            min: Point::new(0, 0),
            max: Point::new(1000, 1000),
        };
        let vp = Viewport::cover(bounds, &extents).unwrap();
        let corner = |x, y| {
            let corner = vp.cell_to_screen(Point::new(x, y));
            (corner.x.as_f32().round(), corner.y.as_f32().round())
        };
        assert_eq!(corner(0, 1000), (100., -50.));
        assert_eq!(corner(1000, 0), (900., 750.));
    }

    #[test]
    fn looking_at_an_area_centers_it_with_some_margin() {
        let bounds = Bounds {
            origin: point(px(100.), px(50.)),
            size: size(px(800.), px(600.)),
        };
        let rect = |x0, y0, x1, y1| Rect {
            min: Point::new(x0, y0),
            max: Point::new(x1, y1),
        };
        let mut vp = Viewport::fit(bounds, &rect(-500, 0, 9500, 10000), 0.9).unwrap();
        vp.look_at(bounds, &rect(4000, 3000, 4300, 3100), 100.);
        assert_eq!(vp.screen_to_cell(bounds.center()), Point::new(4150, 3050));
        assert_eq!(vp.scale, 0.5);
        vp.look_at(bounds, &rect(4000, 3000, 4000, 3010), 1200.);
        assert_eq!(vp.scale, 0.5);
    }
}
