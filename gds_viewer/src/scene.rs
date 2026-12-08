//! Turns the GDS model into flat, triangulated geometry ready to draw.
//!
//! GDSII ──flatten()──▶ shapes + labels ──Scene::build()──▶ Scene (one LayerGeometry per layer)

use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
};

use gdsii::{
    cell::GDSIICell,
    element::{GDSIIElement, GDSIIPath},
    library::GDSIILibrary,
    path_type::PathType,
};

/// Max SREF nesting depth; protects against cyclic references in a broken file.
const MAX_DEPTH: usize = 64;

/// A drawing layer: GDS layers are really (layer, datatype) pairs.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LayerKey {
    pub layer: i16,
    pub datatype: i16,
}

/// One flattened polygon in world (database) units, hierarchy already applied.
/// Closed ring; the last point is NOT a repeat of the first.
pub struct Shape {
    pub key: LayerKey,
    pub points: Vec<[f64; 2]>,
}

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
    fn empty() -> Self {
        Self {
            min: [f64::INFINITY; 2],
            max: [f64::NEG_INFINITY; 2],
        }
    }

    fn contains(&self, p: [f64; 2], margin: f64) -> bool {
        p[0] >= self.min[0] - margin
            && p[0] <= self.max[0] + margin
            && p[1] >= self.min[1] - margin
            && p[1] <= self.max[1] + margin
    }

    fn add(&mut self, p: [f64; 2]) {
        self.min[0] = self.min[0].min(p[0]);
        self.min[1] = self.min[1].min(p[1]);
        self.max[0] = self.max[0].max(p[0]);
        self.max[1] = self.max[1].max(p[1]);
    }

    pub fn is_valid(&self) -> bool {
        self.min[0] <= self.max[0] && self.min[1] <= self.max[1]
    }
}

/// A TEXT element, flattened: hierarchy offsets already applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    /// Anchor point in world (database) units.
    pub position: [f64; 2],
    /// GDSII MAG: the text height in user units.
    pub magnification: f64,
    /// GDSII TEXTTYPE; labels are grouped by it in the panel.
    pub text_type: i16,
}

/// What `flatten` collects.
#[derive(Default)]
struct Flat {
    shapes: Vec<Shape>,
    labels: Vec<Label>,
}

pub struct Scene {
    /// BTreeMap gives a stable draw order (by layer, then datatype).
    pub layers: BTreeMap<LayerKey, LayerGeometry>,
    pub labels: Vec<Label>,
    /// Indices into `labels`, grouped by text type.
    pub label_groups: BTreeMap<i16, Vec<usize>>,
    pub bbox: BBox,
    /// The cell this scene was built from.
    pub cell: String,
}

impl Scene {
    /// Flattens `cell` (and everything it references) into drawable geometry.
    pub fn build(library: &GDSIILibrary, cell: &str) -> Self {
        let mut flat = Flat::default();
        flatten(library, cell, [0.0, 0.0], 0, &mut flat);

        let mut layers: BTreeMap<LayerKey, LayerGeometry> = BTreeMap::new();
        let mut bbox = BBox::empty();
        flat.labels.iter().for_each(|l| bbox.add(l.position));

        for shape in &flat.shapes {
            if shape.points.len() < 3 {
                continue;
            }
            shape.points.iter().for_each(|p| bbox.add(*p));

            let flat: Vec<f64> = shape.points.iter().flat_map(|p| [p[0], p[1]]).collect();
            let Ok(tris) = earcutr::earcut(&flat, &[], 2) else {
                continue;
            };

            let ring: Vec<[f32; 2]> = shape
                .points
                .iter()
                .map(|p| [p[0] as f32, p[1] as f32])
                .collect();
            layers.entry(shape.key).or_default().add_shape(ring, &tris);
        }

        let mut label_groups: BTreeMap<i16, Vec<usize>> = BTreeMap::new();
        for (i, label) in flat.labels.iter().enumerate() {
            label_groups.entry(label.text_type).or_default().push(i);
        }

        Self {
            layers,
            label_groups,
            labels: flat.labels,
            bbox,
            cell: cell.to_string(),
        }
    }

    /// The smallest visible shape under `p` (world units).
    /// `visible` decides per shape (layer and shape visibility combined).
    ///
    /// Shapes that contain `p` win. If none does, the smallest shape with an
    /// edge within `tolerance` of `p` is picked, so thin shapes stay clickable
    /// when zoomed out. On equal area, the layer drawn on top wins.
    pub fn hit_test(
        &self,
        p: [f64; 2],
        tolerance: f64,
        visible: impl Fn(ShapeId) -> bool,
    ) -> Option<ShapeId> {
        let mut inside: Option<(f64, ShapeId)> = None;
        let mut near: Option<(f64, ShapeId)> = None;

        // Reverse order (top layer first) + strict `<` below = top layer wins ties.
        for (key, geom) in self.layers.iter().rev() {
            for (index, ring) in geom.outlines.iter().enumerate().rev() {
                let area = geom.areas[index];
                let id = ShapeId { key: *key, index };
                if !visible(id) {
                    continue;
                }

                // Cheap rejections first: a shape not smaller than the best
                // hit so far can't win, and neither can one whose bbox misses p.
                if inside.is_some_and(|(best, _)| area >= best)
                    || !geom.bboxes[index].contains(p, tolerance)
                {
                    continue;
                }
                if point_in_polygon(p, ring) {
                    inside = Some((area, id));
                } else if inside.is_none()
                    && near.is_none_or(|(best, _)| area < best)
                    && distance_to_ring(p, ring) <= tolerance
                {
                    near = Some((area, id));
                }
            }
        }
        inside.or(near).map(|(_, id)| id)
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

/// One shape in the scene: its layer and index into that layer's `outlines`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ShapeId {
    pub key: LayerKey,
    pub index: usize,
}

/// Even-odd ray casting.
fn point_in_polygon(p: [f64; 2], ring: &[[f32; 2]]) -> bool {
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
fn distance_to_ring(p: [f64; 2], ring: &[[f32; 2]]) -> f64 {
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

/// Cells that no SREF refers to.
pub fn top_cells(library: &GDSIILibrary) -> Vec<String> {
    let referenced: HashSet<&str> = library
        .cells
        .iter()
        .flat_map(|c| c.elements.iter())
        .filter_map(|e| match e {
            GDSIIElement::SRef(s) => Some(s.cell.as_str()),
            _ => None,
        })
        .collect();

    library
        .cells
        .iter()
        .filter(|c| !referenced.contains(c.name.as_str()))
        .map(|c| c.name.clone())
        .collect()
}

fn find_cell<'a>(library: &'a GDSIILibrary, name: &str) -> Option<&'a GDSIICell> {
    library.cells.iter().find(|c| c.name == name)
}

/// Recursively collects the shapes of `cell_name`, translated by `offset`.
/// TODO: STRANS / ANGLE / MAG once the parser reads them (needs a full affine transform).
fn flatten(
    library: &GDSIILibrary,
    cell_name: &str,
    offset: [f64; 2],
    depth: usize,
    out: &mut Flat,
) {
    if depth > MAX_DEPTH {
        eprintln!("SREF depth limit reached at cell {cell_name:?} (cyclic reference?)");
        return;
    }
    let Some(cell) = find_cell(library, cell_name) else {
        eprintln!("SREF to unknown cell {cell_name:?}");
        return;
    };

    let tr = |&(x, y): &(i32, i32)| [x as f64 + offset[0], y as f64 + offset[1]];

    for element in &cell.elements {
        match element {
            GDSIIElement::Boundary(b) => {
                let mut points: Vec<[f64; 2]> = b.coordinates.iter().map(tr).collect();
                if points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                out.shapes.push(Shape {
                    key: LayerKey {
                        layer: b.layer,
                        datatype: b.datatype,
                    },
                    points,
                });
            }
            GDSIIElement::Path(p) => {
                let centerline: Vec<[f64; 2]> = p.coordinates.iter().map(tr).collect();
                if let Some(points) = path_to_polygon(p, &centerline) {
                    out.shapes.push(Shape {
                        key: LayerKey {
                            layer: p.layer,
                            datatype: p.datatype,
                        },
                        points,
                    });
                }
            }
            GDSIIElement::SRef(s) => {
                let o = [
                    offset[0] + s.position.0 as f64,
                    offset[1] + s.position.1 as f64,
                ];
                flatten(library, &s.cell, o, depth + 1, out);
            }
            GDSIIElement::Text(t) => {
                out.labels.push(Label {
                    text: t.text.clone(),
                    position: tr(&t.position),
                    magnification: t.magnification,
                    text_type: t.text_type,
                });
            }
        }
    }
}

/// Outline of a PATH: the centerline offset by ±width/2 on both sides, with
/// mitered joins (exact for Manhattan paths). Round ends are approximated as
/// half-width extensions.
fn path_to_polygon(path: &GDSIIPath, centerline: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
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
    use gdsii::gds::GDSIIParser;

    #[test]
    fn inv_gds_flattens() {
        let gds = GDSIIParser::parse("testdata/inv.gds").unwrap();
        let tops = top_cells(&gds.library);
        assert_eq!(tops, vec!["inv1".to_string()]);
        let scene = Scene::build(&gds.library, &tops[0]);
        let n_tris: usize = scene.layers.values().map(|g| g.indices.len() / 3).sum();
        let n_shapes: usize = scene.layers.values().map(|g| g.outlines.len()).sum();
        println!(
            "top {:?} bbox {:?} shapes {n_shapes} tris {n_tris} layers {}",
            scene.cell,
            scene.bbox,
            scene.layers.len()
        );
        assert!(scene.bbox.is_valid());
        for g in scene.layers.values() {
            assert_eq!(g.indices.len() % 3, 0);
            assert!(g.indices.iter().all(|&i| (i as usize) < g.vertices.len()));
            // per-shape index ranges are contiguous and cover all triangles
            assert_eq!(g.index_ranges.len(), g.outlines.len());
            let mut next = 0;
            for r in &g.index_ranges {
                assert_eq!(r.start, next);
                assert_eq!(r.len() % 3, 0);
                next = r.end;
            }
            assert_eq!(next, g.indices.len());
        }
    }

    #[test]
    fn scene_renders_only_selected_cell() {
        let gds = GDSIIParser::parse("testdata/inv.gds").unwrap();
        let lib = &gds.library;
        let count = |cell: &str| -> usize {
            Scene::build(lib, cell)
                .layers
                .values()
                .map(|g| g.outlines.len())
                .sum()
        };
        let top = &top_cells(lib)[0];
        let child = &lib.cells.iter().find(|c| &c.name != top).unwrap().name;
        let child_direct = lib
            .cells
            .iter()
            .find(|c| &c.name == child)
            .unwrap()
            .elements
            .len();

        // the child has no SREFs: its scene is exactly its own elements
        assert_eq!(count(child), child_direct);
        // the top cell contains (placements of) the child, so it has more
        assert!(count(top) > count(child));
        // unknown cell: empty scene, no panic
        assert_eq!(count("does-not-exist"), 0);
    }

    #[test]
    fn labels_follow_sref_offsets() {
        use gdsii::{
            cell::GDSIICell,
            element::{GDSIISRef, GDSIIText},
        };
        let text = |text: &str, position| {
            GDSIIElement::Text(GDSIIText {
                text: text.into(),
                position,
                text_type: 0,
                magnification: 1.0,
            })
        };
        let mut lib = GDSIILibrary::new();
        lib.cells.push(GDSIICell {
            name: "child".into(),
            elements: vec![text("A", (10, 20))],
        });
        lib.cells.push(GDSIICell {
            name: "top".into(),
            elements: vec![
                text("VDD", (-5, 0)),
                GDSIIElement::SRef(GDSIISRef {
                    cell: "child".into(),
                    position: (100, 200),
                }),
                GDSIIElement::SRef(GDSIISRef {
                    cell: "child".into(),
                    position: (300, 0),
                }),
            ],
        });

        let scene = Scene::build(&lib, "top");
        let got: Vec<(&str, [f64; 2])> = scene
            .labels
            .iter()
            .map(|l| (l.text.as_str(), l.position))
            .collect();
        assert_eq!(
            got,
            vec![
                ("VDD", [-5.0, 0.0]),
                ("A", [110.0, 220.0]),
                ("A", [310.0, 20.0])
            ]
        );
        // labels alone still give a usable bounding box to fit the view to
        assert!(scene.bbox.is_valid());
        assert_eq!(scene.bbox.min, [-5.0, 0.0]);
        assert_eq!(scene.bbox.max, [310.0, 220.0]);

        // the child on its own: only its label, at its own coordinates
        assert_eq!(Scene::build(&lib, "child").labels[0].position, [10.0, 20.0]);
    }

    fn square_scene() -> Scene {
        // two overlapping squares: layer 1 at (0..10), layer 2 at (5..15) drawn on top
        let mut layers = BTreeMap::new();
        for (layer, o) in [(1, 0.0f32), (2, 5.0)] {
            let ring = vec![[o, o], [o + 10.0, o], [o + 10.0, o + 10.0], [o, o + 10.0]];
            let mut geom = LayerGeometry::default();
            geom.add_shape(ring, &[]);
            layers.insert(LayerKey { layer, datatype: 0 }, geom);
        }
        Scene {
            layers,
            labels: vec![],
            label_groups: BTreeMap::new(),
            bbox: BBox::empty(),
            cell: String::new(),
        }
    }

    #[test]
    fn hit_test_picks_topmost_visible() {
        let scene = square_scene();
        let l1 = LayerKey {
            layer: 1,
            datatype: 0,
        };
        let l2 = LayerKey {
            layer: 2,
            datatype: 0,
        };
        let all = |_| true;

        assert_eq!(
            scene.hit_test([2.0, 2.0], 0.0, all).map(|h| h.key),
            Some(l1)
        );
        // overlap, equal areas: the top layer wins
        assert_eq!(
            scene.hit_test([7.0, 7.0], 0.0, all).map(|h| h.key),
            Some(l2)
        );
        // hidden layers are skipped
        assert_eq!(
            scene
                .hit_test([7.0, 7.0], 0.0, |s| s.key != l2)
                .map(|h| h.key),
            Some(l1)
        );
        // empty space
        assert_eq!(scene.hit_test([30.0, 30.0], 0.0, all), None);
        // just outside, but within tolerance of an edge
        assert_eq!(
            scene.hit_test([-0.5, 2.0], 1.0, all).map(|h| h.key),
            Some(l1)
        );
        assert_eq!(scene.hit_test([-2.0, 2.0], 1.0, all), None);
    }

    #[test]
    fn hit_test_picks_smallest() {
        // big square on the TOP layer, small square inside it on the bottom layer
        let big = LayerKey {
            layer: 9,
            datatype: 0,
        };
        let small = LayerKey {
            layer: 1,
            datatype: 0,
        };
        let mut scene = Scene {
            layers: BTreeMap::new(),
            labels: vec![],
            label_groups: BTreeMap::new(),
            bbox: BBox::empty(),
            cell: String::new(),
        };
        let sq = |o: f32, s: f32| vec![[o, o], [o + s, o], [o + s, o + s], [o, o + s]];
        scene
            .layers
            .entry(big)
            .or_default()
            .add_shape(sq(0.0, 100.0), &[]);
        scene
            .layers
            .entry(small)
            .or_default()
            .add_shape(sq(40.0, 10.0), &[]);
        let all = |_| true;

        assert_eq!(scene.layers[&big].areas, vec![10_000.0]);
        assert_eq!(
            scene.hit_test([45.0, 45.0], 0.0, all).map(|h| h.key),
            Some(small)
        );
        assert_eq!(
            scene.hit_test([5.0, 5.0], 0.0, all).map(|h| h.key),
            Some(big)
        );
        // a point inside a shape beats a smaller shape that is only near
        assert_eq!(
            scene.hit_test([39.5, 45.0], 1.0, all).map(|h| h.key),
            Some(big)
        );
        // only near shapes: smallest one wins
        assert_eq!(
            scene.hit_test([100.5, 50.0], 1.0, all).map(|h| h.key),
            Some(big)
        );
    }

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
