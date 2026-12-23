use super::{
    EdgeRelation, Relation,
    edge_scan::{crossings, outward, relate},
};
use crate::edge::{Direction, Edge};

impl EdgeRelation {
    pub fn compute_overlap(first: Edge, second: Edge) -> Option<i32> {
        let direction = first.direction()?;
        if second.direction()? != direction.opposite() {
            return None;
        }

        let (near, far) = match direction {
            Direction::Up => (second.start.x, first.start.x),
            Direction::Down => (first.start.x, second.start.x),
            Direction::Left => (second.start.y, first.start.y),
            Direction::Right => (first.start.y, second.start.y),
        };
        far.checked_sub(near).filter(|&distance| distance > 0)
    }
}

pub(super) fn overlaps(first: &[Edge], second: &[Edge], max_distance: i32) -> Vec<EdgeRelation> {
    second
        .iter()
        .flat_map(|&base| {
            relate(
                first,
                second,
                base,
                Relation::Overlap,
                |direction, low, high| opposite_side(first, second, base, direction, low, high),
            )
        })
        .filter(|overlap| overlap.distance <= max_distance)
        .collect()
}

fn opposite_side(
    first: &[Edge],
    second: &[Edge],
    base: Edge,
    direction: Direction,
    low: i32,
    high: i32,
) -> Option<Edge> {
    let end = outward(base, direction);
    let base_crossings = crossings(second, direction, low, high);
    if base_crossings.get(&end)?.exits <= 0 {
        return None;
    }
    let (&start, _) = base_crossings.range(..end).next_back()?;

    let first_crossings = crossings(first, direction, low, high);
    if first_crossings.contains_key(&end) {
        return None;
    }
    let (&position, crossing) = first_crossings.range(..end).next_back()?;
    (crossing.exits < 0 && position > start).then_some(crossing.edge)
}

pub(super) fn full_overlap(first: &[Edge], second: &[Edge]) -> Option<EdgeRelation> {
    if !overlaps(first, second, i32::MAX).is_empty() {
        return None;
    }
    [(first, second), (second, first)]
        .into_iter()
        .flat_map(|(cover, covered)| {
            covered.iter().flat_map(move |&base| {
                relate(
                    cover,
                    covered,
                    base,
                    Relation::Overlap,
                    |direction, low, high| far_side(cover, covered, base, direction, low, high),
                )
            })
        })
        .min_by_key(|overlap| overlap.distance)
}

fn far_side(
    cover: &[Edge],
    covered: &[Edge],
    base: Edge,
    direction: Direction,
    low: i32,
    high: i32,
) -> Option<Edge> {
    let end = outward(base, direction);
    if crossings(covered, direction, low, high).get(&end)?.exits <= 0 {
        return None;
    }
    let cover_crossings = crossings(cover, direction, low, high);
    let (_, crossing) = cover_crossings.range(..end).next_back()?;
    (crossing.exits < 0).then_some(crossing.edge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    fn edge(start: (i32, i32), end: (i32, i32)) -> Edge {
        Edge::from_vertices(Point::new(start.0, start.1), Point::new(end.0, end.1), 1)
    }

    #[test]
    fn overlap_needs_the_inside_of_both_edges_between_them() {
        let (down, up) = (edge((0, 9), (0, 0)), edge((5, 0), (5, 9)));
        assert_eq!(EdgeRelation::compute_overlap(down, up), Some(5));
        assert_eq!(EdgeRelation::compute_overlap(up, down), Some(5));

        let (right, left) = (edge((0, 0), (9, 0)), edge((9, 7), (0, 7)));
        assert_eq!(EdgeRelation::compute_overlap(right, left), Some(7));
        assert_eq!(EdgeRelation::compute_overlap(left, right), Some(7));

        let outside = edge((5, 9), (5, 0));
        assert_eq!(
            EdgeRelation::compute_overlap(edge((0, 0), (0, 9)), outside),
            None
        );
        assert_eq!(EdgeRelation::compute_overlap(up, up), None);
    }
}
