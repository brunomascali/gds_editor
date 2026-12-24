use std::f64::consts::{FRAC_PI_2, PI};

use crate::{Boundary, Path, PathType, Point};

const ROUND_END_SEGMENTS: usize = 8;
const SHARPEST_MITER: f64 = 0.1;

type Vector = (f64, f64);

impl Path {
    pub fn outline(&self) -> Option<Boundary> {
        let half = f64::from(self.width.unsigned_abs()) / 2.;
        let mut spine = self.coordinates.clone();
        spine.dedup();
        if half == 0. || spine.len() < 2 {
            return None;
        }

        let mut spine: Vec<Vector> = spine
            .iter()
            .map(|p| (f64::from(p.x), f64::from(p.y)))
            .collect();
        let directions: Vec<Vector> = spine.windows(2).map(|p| direction(p[0], p[1])).collect();
        let (first, last) = (directions[0], directions[directions.len() - 1]);
        let (start, end) = match self.path_type {
            PathType::Flush | PathType::Round => (0., 0.),
            PathType::HalfSquare => (half, half),
            PathType::Custom { start, end } => (f64::from(start), f64::from(end)),
        };
        let tail = spine.len() - 1;
        spine[0] = moved(spine[0], first, -start);
        spine[tail] = moved(spine[tail], last, end);

        let offsets: Vec<Vector> = (0..spine.len())
            .map(|i| {
                let before = directions[i.saturating_sub(1)];
                let after = directions[i.min(directions.len() - 1)];
                miter(before, after)
            })
            .collect();
        let side = |sign: f64| {
            let offset = move |(&p, &offset): (&Vector, &Vector)| moved(p, offset, sign * half);
            spine.iter().zip(&offsets).map(offset).collect::<Vec<_>>()
        };

        let mut points = side(-1.);
        if self.path_type == PathType::Round {
            points.extend(cap(spine[tail], last, half));
        }
        points.extend(side(1.).into_iter().rev());
        if self.path_type == PathType::Round {
            points.extend(cap(spine[0], (-first.0, -first.1), half));
        }
        let mut coordinates: Vec<Point> = points
            .into_iter()
            .map(|(x, y)| Point::new(x.round() as i32, y.round() as i32))
            .collect();
        coordinates.push(coordinates[0]);
        coordinates.dedup();
        Some(Boundary {
            layer: self.layer,
            datatype: self.datatype,
            coordinates,
            ..Default::default()
        })
    }
}

fn direction(from: Vector, to: Vector) -> Vector {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx.hypot(dy);
    (dx / length, dy / length)
}

fn moved(p: Vector, along: Vector, distance: f64) -> Vector {
    (p.0 + along.0 * distance, p.1 + along.1 * distance)
}

fn miter(before: Vector, after: Vector) -> Vector {
    let normal = |d: Vector| (-d.1, d.0);
    let (a, b) = (normal(before), normal(after));
    let scale = 1. + a.0 * b.0 + a.1 * b.1;
    if scale < SHARPEST_MITER {
        return a;
    }
    ((a.0 + b.0) / scale, (a.1 + b.1) / scale)
}

fn cap(center: Vector, outward: Vector, radius: f64) -> impl Iterator<Item = Vector> {
    let facing = outward.1.atan2(outward.0);
    (1..ROUND_END_SEGMENTS).map(move |i| {
        let angle = facing - FRAC_PI_2 + PI * i as f64 / ROUND_END_SEGMENTS as f64;
        moved(center, (angle.cos(), angle.sin()), radius)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BooleanOperation, combine};

    fn path(path_type: PathType, points: &[(i32, i32)]) -> Path {
        Path {
            layer: 13,
            datatype: 4,
            path_type,
            width: 20,
            coordinates: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ..Default::default()
        }
    }

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Boundary {
        Boundary::rectangle(13, Point::new(x0, y0), Point::new(x1, y1)).unwrap()
    }

    fn assert_covers(path: Path, expected: &[Boundary]) {
        let outline = path.outline().unwrap();
        assert_eq!((outline.layer, outline.datatype), (13, 4));
        assert_eq!(outline.coordinates.first(), outline.coordinates.last());
        let difference = combine([&outline], expected, BooleanOperation::Xor, 13);
        assert!(difference.is_empty(), "{outline:?}");
    }

    #[test]
    fn ends_follow_the_path_type() {
        let line = [(0, 0), (100, 0)];
        assert_covers(path(PathType::Flush, &line), &[rect(0, -10, 100, 10)]);
        assert_covers(
            path(PathType::HalfSquare, &line),
            &[rect(-10, -10, 110, 10)],
        );
        let custom = PathType::Custom { start: 5, end: 30 };
        assert_covers(path(custom, &line), &[rect(-5, -10, 130, 10)]);

        let round = path(PathType::Round, &line).outline().unwrap();
        let area = round.area() as f64;
        assert!((2300. ..2315.).contains(&area), "{area}");
    }

    #[test]
    fn corners_are_filled_whatever_the_turn() {
        let l = path(PathType::Flush, &[(0, 0), (100, 0), (100, 80)]);
        assert_covers(l, &[rect(0, -10, 110, 10), rect(90, -10, 110, 80)]);
        let z = path(
            PathType::Flush,
            &[(0, 80), (0, 0), (0, 0), (50, 0), (50, -60)],
        );
        assert_covers(
            z,
            &[
                rect(-10, -10, 10, 80),
                rect(-10, -10, 60, 10),
                rect(40, -60, 60, 10),
            ],
        );
    }

    #[test]
    fn paths_without_width_or_length_have_no_outline() {
        assert_eq!(path(PathType::Flush, &[(0, 0), (0, 0)]).outline(), None);
        assert_eq!(path(PathType::Flush, &[]).outline(), None);
        let mut thin = path(PathType::Flush, &[(0, 0), (10, 0)]);
        thin.width = 0;
        assert_eq!(thin.outline(), None);
    }
}
