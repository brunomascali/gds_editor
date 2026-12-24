use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    pub from: (f32, f32),
    pub to: (f32, f32),
}

pub struct Coverage {
    width: usize,
    stride: usize,
    deltas: Vec<f32>,
    used: Vec<Range<usize>>,
}

impl Coverage {
    pub fn new(width: usize, rows: usize) -> Self {
        let stride = width + 2;
        Self {
            width,
            stride,
            deltas: vec![0.; stride * rows],
            used: vec![usize::MAX..0; rows],
        }
    }

    pub fn add(&mut self, side: &Side, top: f32) {
        let ((from, to), direction) = if side.from.1 < side.to.1 {
            ((side.from, side.to), 1.)
        } else {
            ((side.to, side.from), -1.)
        };
        let (start, end) = (from.1 - top, to.1 - top);
        let rows = self.used.len();
        if start == end || end <= 0. || start >= rows as f32 {
            return;
        }
        let slope = (to.0 - from.0) / (end - start);
        let limit = self.width as f32;
        for row in start.max(0.) as usize..(end.ceil() as usize).min(rows) {
            let (upper, lower) = (start.max(row as f32), end.min(row as f32 + 1.));
            let x_at = |y: f32| (from.0 + (y - start) * slope).clamp(0., limit);
            self.add_to_row(row, x_at(upper), x_at(lower), (lower - upper) * direction);
        }
    }

    fn add_to_row(&mut self, row: usize, a: f32, b: f32, height: f32) {
        let (left, right) = (a.min(b), a.max(b));
        let first = left as usize;
        let last = (right.ceil() as usize).max(first + 1);
        let deltas = &mut self.deltas[row * self.stride..][first..=last];

        if last == first + 1 {
            let part = (left + right) / 2. - first as f32;
            deltas[0] += height * (1. - part);
            deltas[1] += height * part;
        } else {
            let covered_until = |x: f32| {
                let run = (x - left).clamp(0., right - left);
                (run * run / 2. + (x - right).max(0.) * (right - left)) / (right - left)
            };
            let (mut area, mut total) = (0., 0.);
            for (i, delta) in deltas.iter_mut().enumerate() {
                let next_area = covered_until((first + i + 1) as f32);
                let pixel = next_area - area;
                *delta += height * (pixel - total);
                (area, total) = (next_area, pixel);
            }
        }
        let used = &mut self.used[row];
        *used = used.start.min(first)..used.end.max(last + 1);
    }

    pub fn drain(&mut self, mut paint: impl FnMut(usize, usize, f32)) {
        for (row, used) in self.used.iter_mut().enumerate() {
            let range = std::mem::replace(used, usize::MAX..0);
            if range.is_empty() {
                continue;
            }
            let start = range.start;
            let mut sum = 0.;
            let deltas = &mut self.deltas[row * self.stride..][range];
            for (i, delta) in deltas.iter_mut().enumerate() {
                sum += std::mem::take(delta);
                if start + i < self.width {
                    paint(row, start + i, sum.abs().min(1.));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(points: &[(f32, f32)]) -> Vec<Side> {
        let next = points.iter().cycle().skip(1);
        let pairs = points.iter().zip(next);
        pairs.map(|(&from, &to)| Side { from, to }).collect()
    }

    fn covered(shapes: &[&[(f32, f32)]], width: usize, rows: usize, top: f32) -> Vec<Vec<f32>> {
        let mut coverage = Coverage::new(width, rows);
        for side in shapes.iter().flat_map(|shape| sides(shape)) {
            coverage.add(&side, top);
        }
        let mut pixels = vec![vec![0.; width]; rows];
        coverage.drain(|row, x, amount| pixels[row][x] = (amount * 1000.).round() / 1000.);
        pixels
    }

    fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> [(f32, f32); 4] {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    }

    #[test]
    fn a_pixel_is_covered_by_the_part_of_the_shape_inside_it() {
        let shape = rectangle(0.5, 0.25, 2.25, 2.);
        assert_eq!(
            covered(&[&shape], 4, 3, 0.),
            [
                [0.375, 0.75, 0.188, 0.],
                [0.5, 1., 0.25, 0.],
                [0., 0., 0., 0.]
            ]
        );
    }

    #[test]
    fn touching_and_overlapping_shapes_count_once() {
        let touching = [rectangle(0., 0., 1.5, 1.), rectangle(1.5, 0., 3., 1.)];
        assert_eq!(
            covered(&[&touching[0], &touching[1]], 4, 1, 0.),
            [[1., 1., 1., 0.]]
        );
        let overlapping = [rectangle(0., 0., 2., 1.), rectangle(1., 0., 3., 1.)];
        assert_eq!(
            covered(&[&overlapping[0], &overlapping[1]], 4, 1, 0.),
            [[1., 1., 1., 0.]]
        );
    }

    #[test]
    fn shapes_are_cut_at_the_borders() {
        let shape = rectangle(-10., -10., 20., 20.);
        assert_eq!(covered(&[&shape], 3, 2, 5.), [[1., 1., 1.], [1., 1., 1.]]);
        let outside = rectangle(-10., 0., -5., 2.);
        assert_eq!(covered(&[&outside], 2, 1, 0.), [[0., 0.]]);
        let outside = rectangle(5., 0., 8., 2.);
        assert_eq!(covered(&[&outside], 2, 1, 0.), [[0., 0.]]);
    }

    #[test]
    fn slanted_sides_cover_pixels_partly() {
        let triangle = [(0., 0.), (4., 0.), (0., 1.)];
        assert_eq!(
            covered(&[&triangle], 4, 1, 0.),
            [[0.875, 0.625, 0.375, 0.125]]
        );
        let steep = [(0., 0.), (1., 0.), (0., 2.)];
        assert_eq!(covered(&[&steep], 2, 2, 0.), [[0.75, 0.], [0.25, 0.]]);
    }
}
