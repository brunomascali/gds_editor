//! Turns the GDS model into flat, triangulated geometry ready to draw.
//!
//! GDSII ──flatten()──▶ shapes + labels ──Scene::build()──▶ Scene (one LayerGeometry per layer)

mod flatten;
mod geometry;
mod hit_test;
mod path;

use std::collections::BTreeMap;

use gdsii::library::GDSIILibrary;

pub use flatten::{Shape, top_cells};
pub use geometry::{BBox, LayerGeometry};

use flatten::{Flat, flatten};

/// A drawing layer: GDS layers are really (layer, datatype) pairs.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LayerKey {
    pub layer: i16,
    pub datatype: i16,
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
}

/// One shape in the scene: its layer and index into that layer's `outlines`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ShapeId {
    pub key: LayerKey,
    pub index: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gdsii::{element::GDSIIElement, parser::GDSIIParser};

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
}
