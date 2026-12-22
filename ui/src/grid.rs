use gds::Point;
use gpui_kit::{Bounds, Pixels, Window, fill, point, px, rgb, size};

use crate::{colors, units::MICRONS_PER_METER, viewport::Viewport};

const MANUFACTURING_GRID_MICRONS: f64 = 0.0025;
const MAX_GRID_MULTIPLE: i64 = 1000;
const MIN_SPACING_PX: f32 = 16.0;
const DOT_SIZE_PX: f32 = 2.0;

pub fn paint(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    user_unit: f64,
    snap_step: i64,
) {
    let Some(step) = step(vp.scale, user_unit) else {
        return;
    };
    let step = step.max(snap_step);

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

fn step(scale: f32, user_unit: f64) -> Option<i64> {
    if !(scale > 0.0) || !(user_unit > 0.0) {
        return None;
    }
    let mut decade = 10f64.powf(user_unit.log10().floor());
    loop {
        for multiple in [1.0, 2.0, 5.0] {
            let step = (decade * multiple / user_unit).round();
            if step >= 1.0 && step * scale as f64 >= MIN_SPACING_PX as f64 {
                return (step <= i32::MAX as f64).then_some(step as i64);
            }
        }
        decade *= 10.0;
        if !decade.is_finite() {
            return None;
        }
    }
}

pub fn snap_step(db_unit: f64) -> i64 {
    let grid = MANUFACTURING_GRID_MICRONS / (db_unit * MICRONS_PER_METER);
    (1..=MAX_GRID_MULTIPLE)
        .map(|multiple| grid * multiple as f64)
        .find(|step| *step > 0.5 && (step - step.round()).abs() < 1e-6 * step)
        .map_or(1, |step| step.round() as i64)
}

pub fn snap(p: Point, step: i64) -> Point {
    let snap_axis = |v: i32| ((v as f64 / step as f64).round() as i64 * step) as i32;
    Point::new(snap_axis(p.x), snap_axis(p.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER_UNIT: f64 = 1e-4;

    #[test]
    fn step_is_a_round_number_of_user_units() {
        assert_eq!(step(1.0, USER_UNIT), Some(20));
        assert_eq!(step(0.01, USER_UNIT), Some(2000));
        assert_eq!(step(0.0004, USER_UNIT), Some(50_000));
    }

    #[test]
    fn step_never_goes_below_one_database_unit() {
        assert_eq!(step(1000.0, USER_UNIT), Some(1));
        assert_eq!(step(1000.0, 0.003), Some(1));
    }

    #[test]
    fn step_rejects_invalid_input() {
        assert_eq!(step(0.0, USER_UNIT), None);
        assert_eq!(step(1.0, 0.0), None);
    }

    #[test]
    fn snap_rounds_each_axis_to_nearest_multiple() {
        assert_eq!(snap(Point::new(24, -26), 10), Point::new(20, -30));
        assert_eq!(snap(Point::new(25, 0), 50), Point::new(50, 0));
    }

    #[test]
    fn snap_to_one_database_unit_is_identity() {
        assert_eq!(snap(Point::new(7, 3), 1), Point::new(7, 3));
    }

    #[test]
    fn snap_step_is_the_manufacturing_grid_in_database_units() {
        assert_eq!(snap_step(1e-10), 25);
        assert_eq!(snap_step(5e-10), 5);
    }

    #[test]
    fn snap_step_uses_whole_database_units() {
        assert_eq!(snap_step(1e-9), 5);
        assert_eq!(snap_step(5e-9), 1);
        assert_eq!(snap_step(0.0), 1);
    }
}
