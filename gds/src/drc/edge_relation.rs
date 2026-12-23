use crate::{
    Point,
    edge::{Direction, Edge},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Width,
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeRelation {
    pub first: Edge,
    pub second: Edge,
    pub relation: Relation,
    pub distance: i32,
}

impl EdgeRelation {
    pub fn new(first: Edge, second: Edge, relation: Relation) -> Self {
        let distance = match relation {
            Relation::Width => Self::compute_width(first, second),
            Relation::Space => Self::compute_space(first, second),
        }
        .unwrap();

        Self {
            first,
            second,
            relation,
            distance,
        }
    }

    pub fn region(&self) -> [Point; 4] {
        [
            self.first.start,
            self.first.end,
            self.second.start,
            self.second.end,
        ]
    }

    pub fn compute_space(first: Edge, second: Edge) -> Option<i32> {
        let direction = first.direction()?;
        if second.direction()? != direction.opposite() {
            return None;
        }

        let (near, far) = match direction {
            Direction::Up => (first.start.x, second.start.x),
            Direction::Down => (second.start.x, first.start.x),
            Direction::Left => (first.start.y, second.start.y),
            Direction::Right => (second.start.y, first.start.y),
        };
        far.checked_sub(near).filter(|&distance| distance > 0)
    }

    pub fn compute_width(first: Edge, second: Edge) -> Option<i32> {
        let direction = first.direction()?;
        if second.direction()? != direction.opposite() {
            return None;
        }

        match direction {
            Direction::Left | Direction::Right => Some(i32::abs(first.start.y - second.start.y)),
            Direction::Up | Direction::Down => Some(i32::abs(first.start.x - second.start.x)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(start: (i32, i32), end: (i32, i32)) -> Edge {
        Edge::from_vertices(Point::new(start.0, start.1), Point::new(end.0, end.1), 1)
    }

    #[test]
    fn width_is_the_distance_between_opposite_edges() {
        let (down, up) = (edge((0, 9), (0, 0)), edge((5, 0), (5, 9)));
        assert_eq!(EdgeRelation::compute_width(down, up), Some(5));
        assert_eq!(EdgeRelation::compute_width(up, down), Some(5));

        let (right, left) = (edge((0, 0), (9, 0)), edge((9, 7), (0, 7)));
        assert_eq!(EdgeRelation::compute_width(right, left), Some(7));
    }

    #[test]
    fn space_needs_the_outside_of_both_edges_between_them() {
        let (up, down) = (edge((0, 0), (0, 9)), edge((5, 9), (5, 0)));
        assert_eq!(EdgeRelation::compute_space(up, down), Some(5));
        assert_eq!(EdgeRelation::compute_space(down, up), Some(5));

        let (left, right) = (edge((9, 0), (0, 0)), edge((0, 7), (9, 7)));
        assert_eq!(EdgeRelation::compute_space(left, right), Some(7));
        assert_eq!(EdgeRelation::compute_space(right, left), Some(7));

        let (inner_down, inner_up) = (edge((0, 9), (0, 0)), edge((5, 0), (5, 9)));
        assert_eq!(EdgeRelation::compute_space(inner_down, inner_up), None);
        assert_eq!(EdgeRelation::compute_space(up, inner_up), None);
    }

    #[test]
    fn region_is_the_rectangle_between_the_edges() {
        let space = EdgeRelation::new(edge((0, 0), (0, 9)), edge((5, 9), (5, 0)), Relation::Space);
        assert_eq!(
            space.region(),
            [
                Point::new(0, 0),
                Point::new(0, 9),
                Point::new(5, 9),
                Point::new(5, 0),
            ]
        );
    }

    #[test]
    fn edges_without_opposite_directions_have_no_width() {
        let up = edge((0, 0), (0, 9));
        assert_eq!(EdgeRelation::compute_width(up, edge((5, 0), (5, 9))), None);
        assert_eq!(EdgeRelation::compute_width(up, edge((0, 0), (9, 0))), None);

        let diagonal = edge((0, 0), (9, 9));
        assert_eq!(EdgeRelation::compute_width(diagonal, diagonal), None);
    }
}
