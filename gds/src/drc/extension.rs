use super::{
    EdgeRelation, Relation,
    edge_scan::{crossings, outward, relate},
};
use crate::edge::{Direction, Edge};

impl EdgeRelation {
    pub fn compute_extension(first: Edge, second: Edge) -> Option<i32> {
        let direction = first.direction()?;
        if second.direction()? != direction {
            return None;
        }

        match direction {
            Direction::Up => first.start.x.checked_sub(second.start.x),
            Direction::Down => second.start.x.checked_sub(first.start.x),
            Direction::Left => first.start.y.checked_sub(second.start.y),
            Direction::Right => second.start.y.checked_sub(first.start.y),
        }
    }
}

pub(super) fn extensions(first: &[Edge], second: &[Edge], max_distance: i32) -> Vec<EdgeRelation> {
    second
        .iter()
        .flat_map(|&base| {
            relate(
                first,
                second,
                base,
                Relation::Extension,
                |direction, low, high| first_exit(first, second, base, direction, low, high),
            )
        })
        .filter(|extension| extension.distance <= max_distance)
        .collect()
}

fn first_exit(
    first: &[Edge],
    second: &[Edge],
    base: Edge,
    direction: Direction,
    low: i32,
    high: i32,
) -> Option<Edge> {
    let start = outward(base, direction);
    let base_crossings = crossings(second, direction, low, high);
    if base_crossings.get(&start)?.exits <= 0 {
        return None;
    }

    let first_crossings = crossings(first, direction, low, high);
    let (&end, crossing) = first_crossings.range(start..).next()?;
    let enters_again = base_crossings
        .keys()
        .any(|&position| start < position && position < end);
    (crossing.exits > 0 && !enters_again).then_some(crossing.edge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    fn edge(start: (i32, i32), end: (i32, i32)) -> Edge {
        Edge::from_vertices(Point::new(start.0, start.1), Point::new(end.0, end.1), 1)
    }

    #[test]
    fn extension_is_how_far_the_first_edge_is_outside_the_second() {
        let pairs = [
            (edge((7, 0), (7, 9)), edge((5, 0), (5, 9))),
            (edge((3, 9), (3, 0)), edge((5, 9), (5, 0))),
            (edge((9, 7), (0, 7)), edge((9, 5), (0, 5))),
            (edge((0, 3), (9, 3)), edge((0, 5), (9, 5))),
        ];
        for (outer, inner) in pairs {
            assert_eq!(EdgeRelation::compute_extension(outer, inner), Some(2));
            assert_eq!(EdgeRelation::compute_extension(inner, outer), Some(-2));
            assert_eq!(EdgeRelation::compute_extension(outer, outer), Some(0));
        }

        let (up, down) = (edge((0, 0), (0, 9)), edge((5, 9), (5, 0)));
        assert_eq!(EdgeRelation::compute_extension(up, down), None);
    }
}
