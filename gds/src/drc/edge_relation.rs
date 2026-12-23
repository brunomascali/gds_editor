use crate::edge::{Direction, Edge};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Width,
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
        match relation {
            Relation::Width => {
                let distance = Self::compute_width(first, second).unwrap();

                Self {
                    first,
                    second,
                    relation,
                    distance,
                }
            }
        }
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
    use crate::Point;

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
    fn edges_without_opposite_directions_have_no_width() {
        let up = edge((0, 0), (0, 9));
        assert_eq!(EdgeRelation::compute_width(up, edge((5, 0), (5, 9))), None);
        assert_eq!(EdgeRelation::compute_width(up, edge((0, 0), (9, 0))), None);

        let diagonal = edge((0, 0), (9, 9));
        assert_eq!(EdgeRelation::compute_width(diagonal, diagonal), None);
    }
}
