use super::{
    EdgeRelation,
    edge_scan::{extent, outward, trim},
    space::spaces,
};
use crate::{
    Boundary, Point,
    edge::{Direction, Edge},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wide {
    pub wider_than: i32,
    pub longer_than: i32,
}

struct Block {
    min: Point,
    max: Point,
}

pub(super) fn wide_edges(boundary: &Boundary, edges: &[Edge], wide: Wide) -> Vec<Edge> {
    let blocks = wide_blocks(boundary, wide);
    edges
        .iter()
        .flat_map(|&edge| blocks.iter().filter_map(move |block| side_of(block, edge)))
        .collect()
}

pub(super) fn wide_spaces(
    first: (&[Edge], &[Edge]),
    second: (&[Edge], &[Edge]),
    max_distance: i32,
) -> Vec<EdgeRelation> {
    let (first_edges, first_wide) = first;
    let (second_edges, second_wide) = second;
    spaces(first_edges, second_edges, max_distance)
        .into_iter()
        .flat_map(|space| {
            let second_ranges = shared_ranges(space.second, second_wide);
            let mut ranges: Vec<(i32, i32)> = shared_ranges(space.first, first_wide)
                .into_iter()
                .flat_map(|(low, high)| {
                    second_ranges
                        .iter()
                        .map(move |&(from, to)| (low.max(from), high.min(to)))
                })
                .filter(|(low, high)| low < high)
                .collect();
            ranges.sort_unstable();

            let mut merged: Vec<(i32, i32)> = Vec::new();
            for (low, high) in ranges {
                match merged.last_mut() {
                    Some((_, end)) if low <= *end => *end = high.max(*end),
                    _ => merged.push((low, high)),
                }
            }
            merged.into_iter().filter_map(move |(low, high)| {
                let orientation = space.first.orientation()?;
                Some(EdgeRelation::new(
                    trim(space.first, orientation, low, high),
                    trim(space.second, orientation, low, high),
                    space.relation,
                ))
            })
        })
        .collect()
}

fn wide_blocks(boundary: &Boundary, wide: Wide) -> Vec<Block> {
    let sorted = |axis: fn(&Point) -> i32| {
        let mut values: Vec<i32> = boundary.coordinates.iter().map(axis).collect();
        values.sort_unstable();
        values.dedup();
        values
    };
    let (xs, ys) = (sorted(|p| p.x), sorted(|p| p.y));
    if !is_wide(length(&xs), length(&ys), wide) {
        return Vec::new();
    }

    let mut blocks = Vec::new();
    for left in 0..xs.len() - 1 {
        let mut covered = vec![true; ys.len() - 1];
        for right in left..xs.len() - 1 {
            for (row, covered) in covered.iter_mut().enumerate() {
                *covered = *covered && boundary.contains(Point::new(xs[right], ys[row]));
            }
            let width = i64::from(xs[right + 1]) - i64::from(xs[left]);
            for (bottom, top) in runs(&covered) {
                let height = i64::from(ys[top]) - i64::from(ys[bottom]);
                if is_wide(width, height, wide) {
                    blocks.push(Block {
                        min: Point::new(xs[left], ys[bottom]),
                        max: Point::new(xs[right + 1], ys[top]),
                    });
                }
            }
        }
    }
    blocks
}

fn length(sorted: &[i32]) -> i64 {
    match (sorted.first(), sorted.last()) {
        (Some(&first), Some(&last)) => i64::from(last) - i64::from(first),
        _ => 0,
    }
}

fn is_wide(width: i64, height: i64, wide: Wide) -> bool {
    width.min(height) > i64::from(wide.wider_than)
        && width.max(height) > i64::from(wide.longer_than)
}

fn runs(covered: &[bool]) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (row, &covered) in covered.iter().chain([&false]).enumerate() {
        match (covered, start) {
            (true, None) => start = Some(row),
            (false, Some(first)) => {
                runs.push((first, row));
                start = None;
            }
            _ => {}
        }
    }
    runs
}

fn side_of(block: &Block, edge: Edge) -> Option<Edge> {
    let (min, max) = (block.min, block.max);
    let (on_side, low, high) = match edge.direction()? {
        Direction::Up => (edge.start.x == max.x, min.y, max.y),
        Direction::Down => (edge.start.x == min.x, min.y, max.y),
        Direction::Left => (edge.start.y == max.y, min.x, max.x),
        Direction::Right => (edge.start.y == min.y, min.x, max.x),
    };
    let orientation = edge.orientation()?;
    let (start, end) = extent(edge, orientation);
    let (low, high) = (low.max(start), high.min(end));
    (on_side && low < high).then(|| trim(edge, orientation, low, high))
}

fn shared_ranges(edge: Edge, wide: &[Edge]) -> Vec<(i32, i32)> {
    let (Some(direction), Some(orientation)) = (edge.direction(), edge.orientation()) else {
        return Vec::new();
    };
    let (start, end) = extent(edge, orientation);
    wide.iter()
        .filter(|other| {
            other.direction() == Some(direction)
                && outward(**other, direction) == outward(edge, direction)
        })
        .filter_map(|&other| {
            let (low, high) = extent(other, orientation);
            let (low, high) = (low.max(start), high.min(end));
            (low < high).then_some((low, high))
        })
        .collect()
}
