use gds::{Edge, Orientation, Point};
use gpui_kit::{App, BorderStyle, Bounds, PathBuilder, Pixels, Window, outline, point, px, rgb};

use crate::{
    rendering::{
        grid,
        labels::{self, Label},
        painter::segment,
        viewport::Viewport,
    },
    theme::colors,
    units::format_length,
};

const EDGE_REACH_PX: f32 = 16.0;
const MARKER_HALF_SIZE_PX: f32 = 5.0;
const LINE_WIDTH_PX: f32 = 1.5;
const CAP_HALF_LENGTH_PX: f32 = 5.0;
const LABEL_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ruler {
    pub start: Point,
    pub end: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snap {
    pub point: Point,
    pub on_edge: bool,
}

impl Ruler {
    pub fn new(start: Point, end: Point) -> Option<Self> {
        (start != end).then_some(Self { start, end })
    }

    fn text(&self, db_unit: f64) -> String {
        let width = self.start.x.abs_diff(self.end.x) as f64;
        let height = self.start.y.abs_diff(self.end.y) as f64;
        let length = format_length(width.hypot(height), db_unit);
        if width == 0. || height == 0. {
            return length;
        }
        format!(
            "{length} (X {}, Y {})",
            format_length(width, db_unit),
            format_length(height, db_unit)
        )
    }
}

pub fn snap(p: Point, straight_from: Option<Point>, edges: &[Edge], scale: f32, step: i64) -> Snap {
    let (fixed_x, fixed_y) = match straight_from {
        Some(start) if start.x.abs_diff(p.x) >= start.y.abs_diff(p.y) => (None, Some(start.y)),
        Some(start) => (Some(start.x), None),
        None => (None, None),
    };
    let p = Point::new(fixed_x.unwrap_or(p.x), fixed_y.unwrap_or(p.y));

    let reach = (EDGE_REACH_PX / scale).round() as u32;
    let near = |value: i32, a: i32, b: i32| {
        value >= a.min(b).saturating_sub_unsigned(reach)
            && value <= a.max(b).saturating_add_unsigned(reach)
    };
    let nearest = |orientation, value: i32, position: fn(&Edge) -> i32| {
        edges
            .iter()
            .filter(|edge| edge.orientation() == Some(orientation))
            .filter(|edge| near(p.x, edge.start.x, edge.end.x))
            .filter(|edge| near(p.y, edge.start.y, edge.end.y))
            .map(position)
            .min_by_key(|position| position.abs_diff(value))
    };
    let edge_x = match fixed_x {
        Some(_) => None,
        None => nearest(Orientation::Vertical, p.x, |edge| edge.start.x),
    };
    let edge_y = match fixed_y {
        Some(_) => None,
        None => nearest(Orientation::Horizontal, p.y, |edge| edge.start.y),
    };

    let on_grid = grid::snap(p, step);
    Snap {
        point: Point::new(
            fixed_x.or(edge_x).unwrap_or(on_grid.x),
            fixed_y.or(edge_y).unwrap_or(on_grid.y),
        ),
        on_edge: edge_x.is_some() || edge_y.is_some(),
    }
}

pub fn paint_snap(window: &mut Window, vp: &Viewport, snap: Snap) {
    if !snap.on_edge {
        return;
    }
    let half = point(px(MARKER_HALF_SIZE_PX), px(MARKER_HALF_SIZE_PX));
    let center = vp.cell_to_screen(snap.point);
    let marker = Bounds::from_corners(center - half, center + half);
    window.paint_quad(outline(marker, rgb(colors::ACCENT), BorderStyle::Solid));
}

pub fn paint(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    rulers: &[Ruler],
    db_unit: f64,
) {
    for ruler in rulers {
        let (start, end) = (vp.cell_to_screen(ruler.start), vp.cell_to_screen(ruler.end));
        let (dx, dy) = ((end.x - start.x).as_f32(), (end.y - start.y).as_f32());
        let length = dx.hypot(dy);
        if length == 0. {
            continue;
        }

        let cap = point(
            px(-dy / length * CAP_HALF_LENGTH_PX),
            px(dx / length * CAP_HALF_LENGTH_PX),
        );
        let mut path = PathBuilder::stroke(px(LINE_WIDTH_PX));
        segment(&mut path, start, end);
        for tip in [start, end] {
            segment(&mut path, tip - cap, tip + cap);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(colors::ACCENT));
        }

        let ((gap_x, gap_y), anchor) = label_side(dx, dy);
        let middle = point(start.x + px(dx / 2.), start.y + px(dy / 2.));
        let label = Label {
            position: middle + point(px(gap_x), px(gap_y)),
            anchor,
            text: ruler.text(db_unit),
            color: rgb(colors::ACCENT).into(),
            has_backing: true,
        };
        labels::paint_label(window, cx, bounds, label);
    }
}

fn label_side(dx: f32, dy: f32) -> ((f32, f32), (f32, f32)) {
    if dy == 0. {
        ((0., -LABEL_GAP_PX), (0.5, 1.))
    } else if dx == 0. {
        ((LABEL_GAP_PX, 0.), (0., 0.5))
    } else if (dx > 0.) == (dy > 0.) {
        ((LABEL_GAP_PX, 0.), (0., 1.))
    } else {
        ((LABEL_GAP_PX, 0.), (0., 0.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gds::Boundary;

    const DB_UNIT: f64 = 1e-10;

    #[test]
    fn slanted_rulers_also_show_both_directions() {
        let text = |(x, y)| {
            let ruler = Ruler::new(Point::new(0, 0), Point::new(x, y));
            ruler.unwrap().text(DB_UNIT)
        };
        assert_eq!(text((-700, 0)), "0.0700 µm");
        assert_eq!(text((0, 650)), "0.0650 µm");
        assert_eq!(text((300, -400)), "0.0500 µm (X 0.0300 µm, Y 0.0400 µm)");
    }

    fn snapped(p: (i32, i32), straight_from: Option<Point>) -> ((i32, i32), bool) {
        let rectangle = Boundary::rectangle(11, Point::new(3, 7), Point::new(1003, 507)).unwrap();
        let p = Point::new(p.0, p.1);
        let snap = snap(p, straight_from, &rectangle.edges(), 0.1, 25);
        ((snap.point.x, snap.point.y), snap.on_edge)
    }

    #[test]
    fn points_stick_to_nearby_edges_and_otherwise_to_the_grid() {
        assert_eq!(snapped((130, 260), None), ((3, 250), true));
        assert_eq!(snapped((510, 380), None), ((500, 507), true));
        assert_eq!(snapped((1130, 630), None), ((1003, 507), true));
        assert_eq!(snapped((510, 260), None), ((500, 250), false));
        assert_eq!(snapped((60, 900), None), ((50, 900), false));
    }

    #[test]
    fn straight_rulers_stick_to_edges_along_their_own_line() {
        let start = Some(Point::new(-1000, 250));
        assert_eq!(snapped((950, 900), start), ((1003, 250), true));
        assert_eq!(snapped((510, 500), start), ((500, 250), false));

        let start = Some(Point::new(500, -1000));
        assert_eq!(snapped((900, 480), start), ((500, 507), true));
        assert_eq!(snapped((20, 260), start), ((500, 250), false));
    }
}
