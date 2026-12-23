use std::collections::BTreeMap;

use crate::{
    drc::{EdgeRelation, Relation},
    edge::{Direction, Edge},
    space::extent,
    width::trim,
};

pub(crate) struct Crossing {
    pub(crate) exits: i32,
    pub(crate) edge: Edge,
}

pub(crate) fn extensions(first: &[Edge], second: &[Edge], max_distance: i32) -> Vec<EdgeRelation> {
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

pub(crate) fn relate(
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

pub(crate) fn crossings(
    edges: &[Edge],
    direction: Direction,
    low: i32,
    high: i32,
) -> BTreeMap<i64, Crossing> {
    let mut crossings: BTreeMap<i64, Crossing> = BTreeMap::new();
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
        if start > low || end < high {
            continue;
        }
        let crossing = crossings
            .entry(outward(edge, direction))
            .or_insert(Crossing { exits: 0, edge });
        crossing.exits += exits;
        if exits > 0 {
            crossing.edge = edge;
        }
    }
    crossings.retain(|_, crossing| crossing.exits != 0);
    crossings
}

pub(crate) fn outward(edge: Edge, direction: Direction) -> i64 {
    match direction {
        Direction::Up => i64::from(edge.start.x),
        Direction::Down => -i64::from(edge.start.x),
        Direction::Left => i64::from(edge.start.y),
        Direction::Right => -i64::from(edge.start.y),
    }
}
