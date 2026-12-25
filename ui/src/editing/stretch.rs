use gds::{Boundary, Edge, Orientation, Point};
use gpui_kit::{CursorStyle, Pixels};

use crate::rendering::grid;

const REACH_PX: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grip {
    pub index: usize,
    pub side: Edge,
}

impl Grip {
    pub fn nearest<'a>(
        boundaries: impl IntoIterator<Item = (usize, &'a Boundary)>,
        mouse: Point,
        scale: f32,
    ) -> Option<Self> {
        let reach = (REACH_PX / scale).round() as u32;
        boundaries
            .into_iter()
            .map(|(index, boundary)| (index, boundary.sides()))
            .filter(|(_, sides)| sides.iter().all(|side| side.orientation().is_some()))
            .flat_map(|(index, sides)| sides.into_iter().map(move |side| Self { index, side }))
            .filter_map(|grip| Some((grip, distance(&grip.side, mouse)?)))
            .filter(|&(_, distance)| distance <= reach)
            .min_by_key(|&(_, distance)| distance)
            .map(|(grip, _)| grip)
    }

    pub fn cursor(&self) -> CursorStyle {
        match self.side.orientation() {
            Some(Orientation::Horizontal) => CursorStyle::ResizeUpDown,
            _ => CursorStyle::ResizeLeftRight,
        }
    }
}

fn distance(side: &Edge, mouse: Point) -> Option<u32> {
    let (across, along) = match side.orientation()? {
        Orientation::Vertical => (mouse.x, mouse.y),
        Orientation::Horizontal => (mouse.y, mouse.x),
    };
    let (low, high) = side.span()?;
    (low..=high)
        .contains(&along)
        .then_some(side.position()?.abs_diff(across))
}

#[derive(Debug, Clone, Copy)]
pub struct EdgeDrag {
    pub grip: Grip,
    pub press: Point,
    pub press_position: gpui_kit::Point<Pixels>,
    pub mouse: Point,
    pub started: bool,
}

impl EdgeDrag {
    pub fn new(grip: Grip, press: Point, press_position: gpui_kit::Point<Pixels>) -> Self {
        Self {
            grip,
            press,
            press_position,
            mouse: press,
            started: false,
        }
    }

    pub fn position(&self, step: i64) -> Option<i32> {
        let side = self.grip.side;
        let target = grid::snap(side.start + (self.mouse - self.press), step);
        let (unmoved, target) = match side.orientation()? {
            Orientation::Vertical => (self.press.x == self.mouse.x, target.x),
            Orientation::Horizontal => (self.press.y == self.mouse.y, target.y),
        };
        if unmoved {
            return side.position();
        }
        Some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(x0: i32, y0: i32, x1: i32, y1: i32) -> Boundary {
        Boundary::rectangle(11, Point::new(x0, y0), Point::new(x1, y1)).unwrap()
    }

    fn grip_at(x: i32, y: i32) -> Option<(usize, Option<Orientation>, Option<i32>)> {
        let shapes = [rectangle(0, 0, 1000, 500), rectangle(1050, 0, 2000, 500)];
        let boundaries = [(3, &shapes[0]), (8, &shapes[1])];
        Grip::nearest(boundaries, Point::new(x, y), 0.1)
            .map(|grip| (grip.index, grip.side.orientation(), grip.side.position()))
    }

    #[test]
    fn the_nearest_side_within_reach_is_gripped() {
        let vertical = Some(Orientation::Vertical);
        let horizontal = Some(Orientation::Horizontal);
        assert_eq!(grip_at(1020, 250), Some((3, vertical, Some(1000))));
        assert_eq!(grip_at(1030, 250), Some((8, vertical, Some(1050))));
        assert_eq!(grip_at(500, 555), Some((3, horizontal, Some(500))));
        assert_eq!(grip_at(500, 250), None);
        assert_eq!(grip_at(500, 565), None);
        assert_eq!(grip_at(-20, 520), None);
    }

    #[test]
    fn slanted_polygons_have_no_grips() {
        let triangle = Boundary {
            coordinates: [(0, 0), (1000, 0), (0, 1000)]
                .map(|(x, y)| Point::new(x, y))
                .to_vec(),
            ..Default::default()
        };
        assert_eq!(
            Grip::nearest([(0, &triangle)], Point::new(500, 0), 0.1),
            None
        );
    }

    #[test]
    fn a_dragged_side_follows_the_mouse_on_the_grid() {
        let side = Edge::from_vertices(Point::new(1003, 0), Point::new(1003, 500), 11);
        let press = Point::new(1010, 200);
        let mut drag = EdgeDrag::new(Grip { index: 0, side }, press, Default::default());
        assert_eq!(drag.position(25), Some(1003));
        drag.mouse = Point::new(1010, 900);
        assert_eq!(drag.position(25), Some(1003));
        drag.mouse = Point::new(1070, 900);
        assert_eq!(drag.position(25), Some(1075));
        drag.mouse = Point::new(900, 200);
        assert_eq!(drag.position(25), Some(900));
    }
}
