use super::{
    EdgeRelation, Relation,
    edge_scan::{extent, trim},
};
use crate::edge::{Direction, Edge, Orientation};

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

pub(super) fn visible_spaces(
    edges: &[(usize, Edge)],
    max_distance: i32,
) -> Vec<((usize, usize), EdgeRelation)> {
    [
        (Direction::Up, Orientation::Vertical),
        (Direction::Left, Orientation::Horizontal),
    ]
    .into_iter()
    .flat_map(|(direction, orientation)| {
        let leaving = sides(edges, direction, orientation);
        let entering = sides(edges, direction.opposite(), orientation);
        leaving
            .into_iter()
            .flat_map(move |side| nearest(side, &entering, orientation, max_distance))
            .collect::<Vec<_>>()
    })
    .collect()
}

#[derive(Clone, Copy)]
struct Side {
    element: usize,
    edge: Edge,
    position: i32,
    low: i32,
    high: i32,
}

fn sides(edges: &[(usize, Edge)], direction: Direction, orientation: Orientation) -> Vec<Side> {
    let mut sides: Vec<Side> = edges
        .iter()
        .filter(|(_, edge)| edge.direction() == Some(direction))
        .map(|&(element, edge)| {
            let (low, high) = extent(edge, orientation);
            let position = match orientation {
                Orientation::Vertical => edge.start.x,
                Orientation::Horizontal => edge.start.y,
            };
            Side {
                element,
                edge,
                position,
                low,
                high,
            }
        })
        .collect();
    sides.sort_by_key(|side| (side.position, side.low, side.element));
    sides.dedup_by(|next, side| {
        let continues =
            (side.element, side.position, side.high) == (next.element, next.position, next.low);
        if continues {
            side.high = next.high;
            side.edge = match direction {
                Direction::Up | Direction::Right => {
                    Edge::from_vertices(side.edge.start, next.edge.end, side.edge.layer)
                }
                Direction::Down | Direction::Left => {
                    Edge::from_vertices(next.edge.start, side.edge.end, side.edge.layer)
                }
            };
        }
        continues
    });
    sides
}

fn nearest(
    side: Side,
    entering: &[Side],
    orientation: Orientation,
    max_distance: i32,
) -> Vec<((usize, usize), EdgeRelation)> {
    let start = entering.partition_point(|other| other.position < side.position);
    let limit = i64::from(side.position) + i64::from(max_distance);
    let mut open = vec![(side.low, side.high)];
    let mut spaces = Vec::new();

    for other in entering[start..]
        .iter()
        .take_while(|other| i64::from(other.position) <= limit)
    {
        if open.is_empty() {
            break;
        }
        let mut still_open = Vec::new();
        for (from, to) in open {
            let (low, high) = (from.max(other.low), to.min(other.high));
            if low >= high {
                still_open.push((from, to));
                continue;
            }
            still_open.extend([(from, low), (high, to)].into_iter().filter(|(a, b)| a < b));
            if other.position > side.position {
                let (first, second) = if side.element <= other.element {
                    (side, *other)
                } else {
                    (*other, side)
                };
                spaces.push((
                    (first.element, second.element),
                    EdgeRelation::new(
                        trim(first.edge, orientation, low, high),
                        trim(second.edge, orientation, low, high),
                        Relation::Space,
                    ),
                ));
            }
        }
        open = still_open;
    }
    spaces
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
