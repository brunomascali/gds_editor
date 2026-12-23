use super::{
    EdgeRelation, Relation,
    edge_scan::{crossings, outward, relate},
};
use crate::edge::{Direction, Edge};

pub(super) fn enclosures(outer: &[Edge], inner: &[Edge], max_distance: i32) -> Vec<EdgeRelation> {
    inner
        .iter()
        .flat_map(|&base| {
            relate(
                outer,
                inner,
                base,
                Relation::Enclosure,
                |direction, low, high| enclosing_edge(outer, inner, base, direction, low, high),
            )
        })
        .filter(|enclosure| enclosure.distance <= max_distance)
        .collect()
}

fn enclosing_edge(
    outer: &[Edge],
    inner: &[Edge],
    base: Edge,
    direction: Direction,
    low: i32,
    high: i32,
) -> Option<Edge> {
    let end = outward(base, direction);
    let inner_crossings = crossings(inner, direction, low, high);
    if inner_crossings.get(&end)?.exits <= 0 {
        return None;
    }
    let (&start, _) = inner_crossings.range(..end).next_back()?;

    let outer_crossings = crossings(outer, direction, low, high);
    let uncovered = outer_crossings
        .range(start..end)
        .rev()
        .find(|&(&position, crossing)| position > start && crossing.exits > 0);
    if let Some((_, crossing)) = uncovered {
        return Some(crossing.edge);
    }

    let (_, crossing) = outer_crossings.range(end..).next()?;
    (crossing.exits > 0).then_some(crossing.edge)
}
