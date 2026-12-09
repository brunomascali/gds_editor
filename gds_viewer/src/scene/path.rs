//! Outline polygons of PATH elements.

use gdsii::{element::GDSIIPath, path_type::PathType};

/// Outline of a PATH: the centerline offset by ±width/2 on both sides, with
/// mitered joins (exact for Manhattan paths). Round ends are approximated as
/// half-width extensions.
pub(super) fn path_to_polygon(path: &GDSIIPath, centerline: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    // drop repeated points, they have no direction
    let mut pts: Vec<[f64; 2]> = Vec::with_capacity(centerline.len());
    for p in centerline {
        if pts.last() != Some(p) {
            pts.push(*p);
        }
    }
    let hw = (path.width as f64).abs() / 2.0;
    if pts.len() < 2 || hw == 0.0 {
        return None;
    }

    let dir = |a: [f64; 2], b: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        [dx / len, dy / len]
    };
    let normal = |d: [f64; 2]| [-d[1], d[0]];

    // end extensions
    let ext = match path.path_type {
        PathType::Flush => 0.0,
        PathType::Round | PathType::HalfSquare => hw,
    };
    let n = pts.len();
    let d0 = dir(pts[0], pts[1]);
    let dn = dir(pts[n - 2], pts[n - 1]);
    pts[0] = [pts[0][0] - d0[0] * ext, pts[0][1] - d0[1] * ext];
    pts[n - 1] = [pts[n - 1][0] + dn[0] * ext, pts[n - 1][1] + dn[1] * ext];

    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let (m, len) = if i == 0 {
            (normal(dir(pts[0], pts[1])), hw)
        } else if i == n - 1 {
            (normal(dir(pts[n - 2], pts[n - 1])), hw)
        } else {
            let n1 = normal(dir(pts[i - 1], pts[i]));
            let n2 = normal(dir(pts[i], pts[i + 1]));
            let sum = [n1[0] + n2[0], n1[1] + n2[1]];
            let sl = (sum[0] * sum[0] + sum[1] * sum[1]).sqrt();
            if sl < 1e-9 {
                // 180° turn: no sensible miter
                (n1, hw)
            } else {
                let m = [sum[0] / sl, sum[1] / sl];
                let cos = m[0] * n1[0] + m[1] * n1[1];
                (m, (hw / cos).min(4.0 * hw)) // limit sharp-angle spikes
            }
        };
        let p = pts[i];
        left.push([p[0] + m[0] * len, p[1] + m[1] * len]);
        right.push([p[0] - m[0] * len, p[1] - m[1] * len]);
    }

    right.reverse();
    left.extend(right);
    Some(left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manhattan_path_outline() {
        let mut p = GDSIIPath::new();
        p.set_width(2);
        let poly = path_to_polygon(&p, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]).unwrap();
        assert_eq!(
            poly,
            vec![
                [0.0, 1.0],
                [9.0, 1.0],
                [9.0, 10.0],
                [11.0, 10.0],
                [11.0, -1.0],
                [0.0, -1.0]
            ]
        );
    }
}
