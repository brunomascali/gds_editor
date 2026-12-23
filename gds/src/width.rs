use crate::{
    Point,
    drc::{EdgeRelation, Relation},
    edge::{Edge, Orientation},
};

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

pub(crate) fn trim(edge: Edge, orientation: Orientation, low: i32, high: i32) -> Edge {
    let clamp = |p: Point| match orientation {
        Orientation::Vertical => Point::new(p.x, p.y.clamp(low, high)),
        Orientation::Horizontal => Point::new(p.x.clamp(low, high), p.y),
    };
    Edge::from_vertices(clamp(edge.start), clamp(edge.end), edge.layer)
}
