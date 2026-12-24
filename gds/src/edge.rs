use crate::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub fn opposite(self) -> Self {
        match self {
            Direction::Up => Direction::Down,
            Direction::Down => Direction::Up,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Edge {
    pub start: Point,
    pub end: Point,
    pub layer: i16,
}

impl Edge {
    pub fn from_vertices(start: Point, end: Point, layer: i16) -> Self {
        Self { start, end, layer }
    }

    pub fn orientation(&self) -> Option<Orientation> {
        match (self.start.x == self.end.x, self.start.y == self.end.y) {
            (true, false) => Some(Orientation::Vertical),
            (false, true) => Some(Orientation::Horizontal),
            _ => None,
        }
    }

    pub fn direction(&self) -> Option<Direction> {
        match self.orientation()? {
            Orientation::Vertical if self.end.y > self.start.y => Some(Direction::Up),
            Orientation::Vertical => Some(Direction::Down),
            Orientation::Horizontal if self.end.x > self.start.x => Some(Direction::Right),
            Orientation::Horizontal => Some(Direction::Left),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(start: (i32, i32), end: (i32, i32)) -> Edge {
        Edge::from_vertices(Point::new(start.0, start.1), Point::new(end.0, end.1), 1)
    }

    fn orientation(start: (i32, i32), end: (i32, i32)) -> Option<Orientation> {
        edge(start, end).orientation()
    }

    #[test]
    fn direction_points_from_start_to_end() {
        assert_eq!(edge((5, 0), (5, 10)).direction(), Some(Direction::Up));
        assert_eq!(edge((5, 10), (5, 0)).direction(), Some(Direction::Down));
        assert_eq!(edge((10, 5), (0, 5)).direction(), Some(Direction::Left));
        assert_eq!(edge((0, 5), (10, 5)).direction(), Some(Direction::Right));
    }

    #[test]
    fn diagonal_and_zero_length_edges_have_no_direction() {
        assert_eq!(edge((0, 0), (10, 5)).direction(), None);
        assert_eq!(edge((3, 3), (3, 3)).direction(), None);
    }

    #[test]
    fn orientation_ignores_direction() {
        assert_eq!(orientation((5, 0), (5, 10)), Some(Orientation::Vertical));
        assert_eq!(orientation((5, 10), (5, 0)), Some(Orientation::Vertical));
        assert_eq!(orientation((0, 5), (10, 5)), Some(Orientation::Horizontal));
        assert_eq!(orientation((10, 5), (0, 5)), Some(Orientation::Horizontal));
    }

    #[test]
    fn diagonal_and_zero_length_edges_have_no_orientation() {
        assert_eq!(orientation((0, 0), (10, 5)), None);
        assert_eq!(orientation((3, 3), (3, 3)), None);
    }
}
