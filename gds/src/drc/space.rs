use super::{
    EdgeRelation, Relation,
    edge_scan::{extent, trim},
};
use crate::edge::{Direction, Edge};

impl EdgeRelation {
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
}

pub(super) fn spaces(first: &[Edge], second: &[Edge], max_distance: i32) -> Vec<EdgeRelation> {
    first
        .iter()
        .flat_map(|&a| second.iter().filter_map(move |&b| space(a, b)))
        .filter(|space| space.distance <= max_distance)
        .collect()
}

fn space(first: Edge, second: Edge) -> Option<EdgeRelation> {
    EdgeRelation::compute_space(first, second)?;

    let orientation = first.orientation()?;
    let (first_low, first_high) = extent(first, orientation);
    let (second_low, second_high) = extent(second, orientation);
    let low = first_low.max(second_low);
    let high = first_high.min(second_high);
    if low >= high {
        return None;
    }

    Some(EdgeRelation::new(
        trim(first, orientation, low, high),
        trim(second, orientation, low, high),
        Relation::Space,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    fn edge(start: (i32, i32), end: (i32, i32)) -> Edge {
        Edge::from_vertices(Point::new(start.0, start.1), Point::new(end.0, end.1), 1)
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
}
