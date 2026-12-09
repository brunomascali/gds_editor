//! Per-layer triangulated geometry, bounding boxes and polygon math.

use std::ops::Range;

/// Triangulated geometry of one layer, in world units.
#[derive(Default)]
pub struct LayerGeometry {
    pub vertices: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub outlines: Vec<Vec<[f32; 2]>>,
    /// Per shape, parallel to `outlines`: area in db units², computed once.
    pub areas: Vec<f64>,
    /// Per shape, parallel to `outlines`: bounding box, for quick rejection.
    pub bboxes: Vec<BBox>,
    /// Per shape, parallel to `outlines`: its slice of `indices`, so single
    /// shapes can be left out when drawing.
    pub index_ranges: Vec<Range<usize>>,
}

impl LayerGeometry {
    /// Adds one shape: its outline ring and its earcut triangles (indices into `ring`).
    pub fn add_shape(&mut self, ring: Vec<[f32; 2]>, triangles: &[usize]) {
        let base = self.vertices.len() as u32;
        let mut bbox = BBox::empty();
        ring.iter()
            .for_each(|p| bbox.add([p[0] as f64, p[1] as f64]));

        self.vertices.extend_from_slice(&ring);
        let start = self.indices.len();
        self.indices
            .extend(triangles.iter().map(|&i| base + i as u32));
        self.index_ranges.push(start..self.indices.len());
        self.areas.push(polygon_area(&ring));
        self.bboxes.push(bbox);
        self.outlines.push(ring);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BBox {
    pub min: [f64; 2],
    pub max: [f64; 2],
}

impl BBox {
    pub(super) fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 2],
            max: [f64::NEG_INFINITY; 2],
        }
    }

    pub(super) fn contains(&self, p: [f64; 2], margin: f64) -> bool {
        p[0] >= self.min[0] - margin
            && p[0] <= self.max[0] + margin
            && p[1] >= self.min[1] - margin
            && p[1] <= self.max[1] + margin
    }

    pub(super) fn add(&mut self, p: [f64; 2]) {
        self.min[0] = self.min[0].min(p[0]);
        self.min[1] = self.min[1].min(p[1]);
        self.max[0] = self.max[0].max(p[0]);
        self.max[1] = self.max[1].max(p[1]);
    }

    pub fn is_valid(&self) -> bool {
        self.min[0] <= self.max[0] && self.min[1] <= self.max[1]
    }
}

/// Shoelace formula (absolute value: ring orientation doesn't matter).
fn polygon_area(ring: &[[f32; 2]]) -> f64 {
    let mut twice = 0.0;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (xi, yi) = (ring[i][0] as f64, ring[i][1] as f64);
        let (xj, yj) = (ring[j][0] as f64, ring[j][1] as f64);
        twice += xj * yi - xi * yj;
        j = i;
    }
    (twice / 2.0).abs()
}

/// Even-odd ray casting.
pub(super) fn point_in_polygon(p: [f64; 2], ring: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (xi, yi) = (ring[i][0] as f64, ring[i][1] as f64);
        let (xj, yj) = (ring[j][0] as f64, ring[j][1] as f64);
        if (yi > p[1]) != (yj > p[1]) && p[0] < (xj - xi) * (p[1] - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Distance from `p` to the closest edge of the closed ring.
pub(super) fn distance_to_ring(p: [f64; 2], ring: &[[f32; 2]]) -> f64 {
    let mut best = f64::INFINITY;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let a = [ring[j][0] as f64, ring[j][1] as f64];
        let b = [ring[i][0] as f64, ring[i][1] as f64];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0.0 {
            0.0
        } else {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
        };
        let (cx, cy) = (a[0] + t * dx, a[1] + t * dy);
        best = best.min(((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt());
        j = i;
    }
    best
}
