use i_overlay::{
    core::{
        fill_rule::FillRule,
        overlay::{Overlay, ShapeType},
        overlay_rule::OverlayRule,
    },
    i_float::int::point::IntPoint,
};

use crate::{Boundary, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOperation {
    And,
    Or,
    Not,
    Xor,
}

pub fn combine<'a>(
    first: impl IntoIterator<Item = &'a Boundary>,
    second: impl IntoIterator<Item = &'a Boundary>,
    operation: BooleanOperation,
    layer: i16,
) -> Vec<Boundary> {
    overlay(first, second, operation)
        .into_iter()
        .filter_map(|shape| {
            let mut contours = shape.into_iter();
            let outline = contours.next()?;
            Some(Boundary {
                layer,
                coordinates: cut_to_holes(outline, contours.collect()),
                ..Default::default()
            })
        })
        .collect()
}

pub(crate) fn outlines(boundary: &Boundary) -> Vec<Vec<Point>> {
    overlay([boundary], [], BooleanOperation::Or)
        .into_iter()
        .flatten()
        .collect()
}

fn overlay<'a>(
    first: impl IntoIterator<Item = &'a Boundary>,
    second: impl IntoIterator<Item = &'a Boundary>,
    operation: BooleanOperation,
) -> Vec<Vec<Vec<Point>>> {
    let mut overlay = Overlay::<i64>::new(0);
    for boundary in first {
        overlay.add_contour(&contour(boundary), ShapeType::Subject);
    }
    for boundary in second {
        overlay.add_contour(&contour(boundary), ShapeType::Clip);
    }

    let rule = match operation {
        BooleanOperation::And => OverlayRule::Intersect,
        BooleanOperation::Or => OverlayRule::Union,
        BooleanOperation::Not => OverlayRule::Difference,
        BooleanOperation::Xor => OverlayRule::Xor,
    };
    overlay
        .overlay(rule, FillRule::NonZero)
        .into_iter()
        .map(|shape| {
            shape
                .into_iter()
                .map(|contour| {
                    contour
                        .into_iter()
                        .map(|p| Point::new(p.x as i32, p.y as i32))
                        .collect()
                })
                .collect()
        })
        .collect()
}

fn contour(boundary: &Boundary) -> Vec<IntPoint<i64>> {
    boundary
        .edges()
        .iter()
        .map(|edge| IntPoint::new(edge.start.x.into(), edge.start.y.into()))
        .collect()
}

fn cut_to_holes(mut outline: Vec<Point>, mut holes: Vec<Vec<Point>>) -> Vec<Point> {
    let leftmost = |hole: &[Point]| (0..hole.len()).min_by_key(|&i| (hole[i].x, hole[i].y));
    holes.sort_by_key(|hole| leftmost(hole).map(|i| (hole[i].x, hole[i].y)));

    for mut hole in holes {
        let Some(start) = leftmost(&hole) else {
            continue;
        };
        hole.rotate_left(start);
        let Some((index, cut)) = nearest_to_the_left(&outline, hole[0]) else {
            continue;
        };
        let entry = hole[0];
        let path = [cut].into_iter().chain(hole).chain([entry, cut]);
        outline.splice(index + 1..index + 1, path);
    }
    outline.dedup();
    outline
}

fn nearest_to_the_left(outline: &[Point], from: Point) -> Option<(usize, Point)> {
    (0..outline.len())
        .filter_map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            if a.y == b.y || from.y < a.y.min(b.y) || from.y > a.y.max(b.y) {
                return None;
            }
            let rise = i128::from(b.y) - i128::from(a.y);
            let run = i128::from(b.x) - i128::from(a.x);
            let x = i128::from(a.x) + run * (i128::from(from.y) - i128::from(a.y)) / rise;
            let x = x as i32;
            (x <= from.x).then_some((i, Point::new(x, from.y)))
        })
        .max_by_key(|(_, point)| point.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYER: i16 = 100;

    fn polygon(points: &[(i32, i32)]) -> Boundary {
        Boundary {
            coordinates: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ..Default::default()
        }
    }

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Boundary {
        polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    fn area(boundaries: &[Boundary]) -> i64 {
        boundaries.iter().map(Boundary::area).sum()
    }

    fn corners(boundary: &Boundary) -> Vec<(i32, i32)> {
        let mut corners: Vec<_> = boundary.coordinates.iter().map(|p| (p.x, p.y)).collect();
        corners.sort_unstable();
        corners
    }

    #[test]
    fn and_of_poly_and_active_is_the_gate() {
        let poly = [rect(40, -10, 50, 30)];
        let active = [rect(0, 0, 100, 20)];
        let gates = combine(&poly, &active, BooleanOperation::And, LAYER);
        assert_eq!(gates.len(), 1);
        assert_eq!(gates[0].layer, LAYER);
        assert_eq!(corners(&gates[0]), [(40, 0), (40, 20), (50, 0), (50, 20)]);
    }

    #[test]
    fn and_is_empty_without_shared_area() {
        let first = [rect(0, 0, 10, 10)];
        for second in [rect(20, 0, 30, 10), rect(10, 0, 20, 10)] {
            assert!(combine(&first, [&second], BooleanOperation::And, LAYER).is_empty());
        }
        assert!(combine(&first, [], BooleanOperation::And, LAYER).is_empty());
    }

    #[test]
    fn every_operation_keeps_its_own_area() {
        let first = [rect(0, 0, 10, 10)];
        let second = [rect(5, 0, 25, 10)];
        let area = |operation| area(&combine(&first, &second, operation, LAYER));
        assert_eq!(area(BooleanOperation::And), 50);
        assert_eq!(area(BooleanOperation::Or), 250);
        assert_eq!(area(BooleanOperation::Not), 50);
        assert_eq!(area(BooleanOperation::Xor), 200);
    }

    #[test]
    fn polygons_of_one_layer_merge_whatever_their_winding() {
        let mut clockwise = rect(5, 0, 15, 10);
        clockwise.coordinates.reverse();
        let layer = [rect(0, 0, 10, 10), clockwise, rect(15, 0, 20, 10)];
        let merged = combine(&layer, [], BooleanOperation::Or, LAYER);
        assert_eq!(merged.len(), 1);
        assert_eq!(corners(&merged[0]), [(0, 0), (0, 10), (20, 0), (20, 10)]);
    }

    #[test]
    fn holes_are_joined_to_the_outline_by_straight_cuts() {
        let plate = [rect(0, 0, 100, 100)];
        let holes = [
            rect(20, 20, 30, 30),
            rect(60, 20, 70, 30),
            rect(20, 60, 30, 70),
        ];
        let result = combine(&plate, &holes, BooleanOperation::Not, LAYER);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].area(), 10_000 - 300);
        assert!(result[0].contains(Point::new(45, 25)));
        for hole in [(25, 25), (65, 25), (25, 65)] {
            assert!(!result[0].contains(Point::new(hole.0, hole.1)));
        }

        let widths = result[0].widths().unwrap();
        assert_eq!(widths.iter().map(|width| width.distance).min(), Some(20));
        assert_eq!(
            combine(&result, &plate, BooleanOperation::Xor, LAYER)
                .iter()
                .map(Boundary::area)
                .sum::<i64>(),
            300
        );
    }

    #[test]
    fn coordinates_near_the_limits_are_supported() {
        let big = [rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX)];
        let corner = [rect(i32::MAX - 10, i32::MAX - 10, i32::MAX, i32::MAX)];
        let result = combine(&big, &corner, BooleanOperation::And, LAYER);
        assert_eq!(area(&result), 100);
    }
}
