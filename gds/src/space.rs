use crate::{
    drc::{EdgeRelation, Relation},
    edge::{Edge, Orientation},
    width::trim,
};

pub(crate) fn spaces(first: &[Edge], second: &[Edge], max_distance: i32) -> Vec<EdgeRelation> {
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

pub(crate) fn extent(edge: Edge, orientation: Orientation) -> (i32, i32) {
    let (from, to) = match orientation {
        Orientation::Vertical => (edge.start.y, edge.end.y),
        Orientation::Horizontal => (edge.start.x, edge.end.x),
    };
    (from.min(to), from.max(to))
}
