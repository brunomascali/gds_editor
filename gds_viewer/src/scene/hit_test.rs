//! Picking the shape under the cursor.

use super::{
    Scene, ShapeId,
    geometry::{distance_to_ring, point_in_polygon},
};

impl Scene {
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::scene::{BBox, LayerGeometry, LayerKey};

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
}
