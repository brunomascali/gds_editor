use super::{EdgeRelation, Relation, edge_scan::trim};
use crate::edge::{Direction, Edge, Orientation};

impl EdgeRelation {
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

#[derive(Clone, Copy)]
struct Side {
    edge: Edge,
    position: i32,
    low: i32,
    high: i32,
    opens: bool,
}

#[derive(Clone, Copy)]
struct Span {
    first: Side,
    second: Side,
    low: i32,
    high: i32,
}

pub(crate) fn widths(edges: &[Edge], orientation: Orientation) -> Vec<EdgeRelation> {
    let mut sides: Vec<Side> = edges
        .iter()
        .filter(|edge| edge.orientation() == Some(orientation))
        .map(|&edge| side(edge, orientation))
        .collect();
    sides.sort_by_key(|side| side.position);

    let mut limits: Vec<i32> = sides
        .iter()
        .flat_map(|side| [side.low, side.high])
        .collect();
    limits.sort_unstable();
    limits.dedup();

    let mut spans: Vec<Span> = Vec::new();
    for limit in limits.windows(2) {
        for span in slab_spans(&sides, limit[0], limit[1]) {
            let continued = spans.iter_mut().find(|previous| {
                previous.high == span.low
                    && previous.first.edge == span.first.edge
                    && previous.second.edge == span.second.edge
            });
            match continued {
                Some(previous) => previous.high = span.high,
                None => spans.push(span),
            }
        }
    }

    spans
        .into_iter()
        .map(|span| {
            EdgeRelation::new(
                trim(span.first.edge, orientation, span.low, span.high),
                trim(span.second.edge, orientation, span.low, span.high),
                Relation::Width,
            )
        })
        .collect()
}

fn side(edge: Edge, orientation: Orientation) -> Side {
    let (position, from, to) = match orientation {
        Orientation::Vertical => (edge.start.x, edge.start.y, edge.end.y),
        Orientation::Horizontal => (edge.start.y, edge.start.x, edge.end.x),
    };
    Side {
        edge,
        position,
        low: from.min(to),
        high: from.max(to),
        opens: match orientation {
            Orientation::Vertical => to < from,
            Orientation::Horizontal => to > from,
        },
    }
}

fn slab_spans(sides: &[Side], low: i32, high: i32) -> Vec<Span> {
    let crossing: Vec<Side> = sides
        .iter()
        .copied()
        .filter(|side| side.low <= low && side.high >= high)
        .collect();

    let mut spans = Vec::new();
    let mut depth = 0;
    let mut first = None;
    for group in crossing.chunk_by(|a, b| a.position == b.position) {
        let before = depth;
        depth += group
            .iter()
            .map(|side| if side.opens { 1 } else { -1 })
            .sum::<i32>();

        if before == 0 && depth > 0 {
            first = group.iter().copied().find(|side| side.opens);
        } else if before > 0 && depth == 0 {
            let second = group.iter().copied().find(|side| !side.opens);
            if let (Some(first), Some(second)) = (first.take(), second) {
                spans.push(Span {
                    first,
                    second,
                    low,
                    high,
                });
            }
        }
    }
    spans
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
