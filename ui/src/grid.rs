use gds::Point;
use gpui_kit::{Bounds, Pixels, Window, fill, point, px, rgb, size};

use crate::{colors, viewport::Viewport};

const MIN_SPACING_PX: f32 = 16.0;
const DOT_SIZE_PX: f32 = 2.0;

pub fn paint(window: &mut Window, bounds: Bounds<Pixels>, vp: &Viewport) {
    let Some(step) = step(vp.scale) else {
        return;
    };

    let top_left = vp.screen_to_cell(bounds.origin);
    let bottom_right = vp.screen_to_cell(bounds.bottom_right());
    let (min_x, max_x) = (top_left.x as i64, bottom_right.x as i64);
    let (min_y, max_y) = (bottom_right.y as i64, top_left.y as i64);

    let half = DOT_SIZE_PX / 2.0;
    let color = rgb(colors::GRID);

    let mut x = min_x.div_euclid(step) * step;
    while x <= max_x {
        let mut y = min_y.div_euclid(step) * step;
        while y <= max_y {
            let center = vp.cell_to_screen(Point::new(x as i32, y as i32));
            let dot = Bounds {
                origin: point(center.x - px(half), center.y - px(half)),
                size: size(px(DOT_SIZE_PX), px(DOT_SIZE_PX)),
            };
            window.paint_quad(fill(dot, color));
            y += step;
        }
        x += step;
    }
}

fn step(scale: f32) -> Option<i64> {
    if !(scale > 0.0) {
        return None;
    }
    let mut decade: i64 = 1;
    loop {
        for multiple in [1, 2, 5] {
            let step = decade * multiple;
            if step as f32 * scale >= MIN_SPACING_PX {
                return Some(step);
            }
        }
        decade = decade.checked_mul(10)?;
    }
}
