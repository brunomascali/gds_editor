use std::collections::BTreeMap;

use super::{EdgeRelation, Relation};
use crate::{
    Point,
    edge::{Direction, Edge, Orientation},
};

pub(super) struct Crossing {
    pub(super) exits: i32,
    pub(super) edge: Edge,
}

pub(super) fn relate(
    first: &[Edge],
    second: &[Edge],
    base: Edge,
    relation: Relation,
    find: impl Fn(Direction, i32, i32) -> Option<Edge>,
) -> Vec<EdgeRelation> {
    let (Some(direction), Some(orientation)) = (base.direction(), base.orientation()) else {
        return Vec::new();
    };
    let (low, high) = extent(base, orientation);

    let mut limits = vec![low, high];
    for &edge in first.iter().chain(second) {
        if edge.orientation() == Some(orientation) {
            let (start, end) = extent(edge, orientation);
            limits.extend([start, end].into_iter().filter(|&p| low < p && p < high));
        }
    }
    limits.sort_unstable();
    limits.dedup();

    let mut spans: Vec<(Edge, i32, i32)> = Vec::new();
    for limit in limits.windows(2) {
        let (from, to) = (limit[0], limit[1]);
        let Some(edge) = find(direction, from, to) else {
            continue;
        };
        match spans.last_mut() {
            Some((previous, _, end)) if *previous == edge && *end == from => *end = to,
            _ => spans.push((edge, from, to)),
        }
    }

    spans
        .into_iter()
        .map(|(edge, from, to)| {
            EdgeRelation::new(
                trim(edge, orientation, from, to),
                trim(base, orientation, from, to),
                relation,
            )
        })
        .collect()
}

pub(super) fn crossings(
    edges: &[Edge],
    direction: Direction,
    low: i32,
    high: i32,
) -> BTreeMap<i64, Crossing> {
    let mut sides: BTreeMap<i64, Vec<(i32, Edge)>> = BTreeMap::new();
    for &edge in edges {
        let exits = match edge.direction() {
            Some(d) if d == direction => 1,
            Some(d) if d == direction.opposite() => -1,
            _ => continue,
        };
        let Some(orientation) = edge.orientation() else {
            continue;
        };
        let (start, end) = extent(edge, orientation);
        if start <= low && end >= high {
            sides
                .entry(outward(edge, direction))
                .or_default()
                .push((exits, edge));
        }
    }

    sides
        .into_iter()
        .filter_map(|(position, sides)| {
            let exits: i32 = sides.iter().map(|(exits, _)| exits).sum();
            let &(_, edge) = sides
                .iter()
                .find(|(side, _)| exits != 0 && side.signum() == exits.signum())?;
            Some((position, Crossing { exits, edge }))
        })
        .collect()
}

pub(super) fn outward(edge: Edge, direction: Direction) -> i64 {
    match direction {
        Direction::Up => i64::from(edge.start.x),
        Direction::Down => -i64::from(edge.start.x),
        Direction::Left => i64::from(edge.start.y),
        Direction::Right => -i64::from(edge.start.y),
    }
}

pub(super) fn extent(edge: Edge, orientation: Orientation) -> (i32, i32) {
    let (from, to) = match orientation {
        Orientation::Vertical => (edge.start.y, edge.end.y),
        Orientation::Horizontal => (edge.start.x, edge.end.x),
    };
    (from.min(to), from.max(to))
}

pub(super) fn trim(edge: Edge, orientation: Orientation, low: i32, high: i32) -> Edge {
    let clamp = |p: Point| match orientation {
        Orientation::Vertical => Point::new(p.x, p.y.clamp(low, high)),
        Orientation::Horizontal => Point::new(p.x.clamp(low, high), p.y),
    };
    Edge::from_vertices(clamp(edge.start), clamp(edge.end), edge.layer)
}
