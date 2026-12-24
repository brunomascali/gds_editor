use std::collections::HashSet;

use super::{EdgeRelation, Wide, enclosure, extension, overlap, space, wide};
use crate::{BooleanOperation, Boundary, Cell, Edge, IntoDbUnits, combine};

pub struct RelationScanner<'a> {
    cell: &'a Cell,
    max_scan_distance: i32,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Scan<Elements = usize> {
    pub relations: Vec<(Elements, EdgeRelation)>,
    pub unsupported: Vec<usize>,
}

impl<'a> RelationScanner<'a> {
    pub fn new(cell: &'a Cell, max_scan_distance: impl IntoDbUnits, db_unit: f64) -> Self {
        Self {
            cell,
            max_scan_distance: max_scan_distance.into_db_units(db_unit),
        }
    }

    pub fn widths(&self, layer: i16) -> Scan {
        let mut scan = Scan::default();
        for (index, boundary) in self.cell.boundaries_on(layer) {
            match boundary.widths() {
                Some(widths) => scan.relations.extend(
                    widths
                        .into_iter()
                        .filter(|width| width.distance <= self.max_scan_distance)
                        .map(|width| (index, width)),
                ),
                None => scan.unsupported.push(index),
            }
        }
        scan
    }

    pub fn spaces(&self, first_layer: i16, second_layer: i16) -> Scan<(usize, usize)> {
        let mut scan = Scan::default();
        let first = self.shapes(first_layer, &mut scan.unsupported);
        if first_layer == second_layer {
            let edges: Vec<(usize, Edge)> = first
                .iter()
                .flat_map(|shape| shape.edges.iter().map(|&edge| (shape.index, edge)))
                .collect();
            scan.relations = space::visible_spaces(&edges, self.max_scan_distance);
            return scan;
        }
        let second = self.shapes(second_layer, &mut scan.unsupported);

        let mut seen = HashSet::new();
        for a in &first {
            for b in second.iter().filter(|b| self.within_reach(a, b)) {
                let spaces = space::spaces(&a.edges, &b.edges, self.max_scan_distance);
                if spaces.is_empty()
                    || a.boundary.encloses(b.boundary)
                    || b.boundary.encloses(a.boundary)
                {
                    continue;
                }
                scan.relations.extend(
                    spaces
                        .into_iter()
                        .filter(|space| seen.insert(unordered_edges(space)))
                        .map(|space| ((a.index, b.index), space)),
                );
            }
        }
        scan
    }

    pub fn wide_spaces(&self, layer: i16, wide: Wide) -> Scan<(usize, usize)> {
        let mut scan = Scan::default();
        let shapes = self.shapes(layer, &mut scan.unsupported);
        let merged: Vec<_> = combine(
            shapes.iter().map(|shape| shape.boundary),
            [],
            BooleanOperation::Or,
            layer,
        )
        .into_iter()
        .map(|boundary| {
            let edges = boundary.edges();
            let wide = wide::wide_edges(&boundary, &edges, wide);
            (boundary, edges, wide)
        })
        .collect();
        let element = |boundary: &Boundary| {
            shapes
                .iter()
                .find(|shape| boundary.encloses(shape.boundary))
                .map_or(usize::MAX, |shape| shape.index)
        };

        for (position, a) in merged.iter().enumerate() {
            for b in &merged[position + 1..] {
                if a.2.is_empty() || b.2.is_empty() {
                    continue;
                }
                let spaces = wide::wide_spaces((&a.1, &a.2), (&b.1, &b.2), self.max_scan_distance);
                if spaces.is_empty() {
                    continue;
                }
                let elements = (element(&a.0), element(&b.0));
                scan.relations
                    .extend(spaces.into_iter().map(|space| (elements, space)));
            }
        }
        scan
    }

    pub fn extensions(&self, layer: i16, past_layer: i16) -> Scan<(usize, usize)> {
        let mut scan = Scan::default();
        let first = self.shapes(layer, &mut scan.unsupported);
        let other = (layer != past_layer).then(|| self.shapes(past_layer, &mut scan.unsupported));
        let second = other.as_deref().unwrap_or(&first);

        for a in &first {
            for b in second
                .iter()
                .filter(|b| b.index != a.index && self.within_reach(a, b))
            {
                let extensions = extension::extensions(&a.edges, &b.edges, self.max_scan_distance);
                scan.relations.extend(
                    extensions
                        .into_iter()
                        .map(|extension| ((a.index, b.index), extension)),
                );
            }
        }
        scan
    }

    pub fn overlaps(&self, first_layer: i16, second_layer: i16) -> Scan<(usize, usize)> {
        self.overlapping(first_layer, second_layer, |a, b| {
            overlap::overlaps(a, b, self.max_scan_distance)
        })
    }

    pub fn full_overlaps(&self, first_layer: i16, second_layer: i16) -> Scan<(usize, usize)> {
        self.overlapping(first_layer, second_layer, |a, b| {
            overlap::full_overlap(a, b)
                .filter(|overlap| overlap.distance <= self.max_scan_distance)
                .into_iter()
                .collect()
        })
    }

    fn overlapping(
        &self,
        first_layer: i16,
        second_layer: i16,
        measure: impl Fn(&[Edge], &[Edge]) -> Vec<EdgeRelation>,
    ) -> Scan<(usize, usize)> {
        let mut scan = Scan::default();
        let first = self.shapes(first_layer, &mut scan.unsupported);
        let other =
            (first_layer != second_layer).then(|| self.shapes(second_layer, &mut scan.unsupported));

        for (position, a) in first.iter().enumerate() {
            let candidates = match &other {
                Some(second) => second.as_slice(),
                None => &first[position + 1..],
            };
            for b in candidates {
                if bounds_overlap(a.bounds, b.bounds) {
                    scan.relations.extend(
                        measure(&a.edges, &b.edges)
                            .into_iter()
                            .map(|overlap| ((a.index, b.index), overlap)),
                    );
                }
            }
        }
        scan
    }

    pub fn enclosures(&self, layer: i16, around_layer: i16) -> Scan {
        let mut scan = Scan::default();
        let outer = self.shapes(layer, &mut scan.unsupported);
        let merged = combine(
            outer.iter().map(|shape| shape.boundary),
            [],
            BooleanOperation::Or,
            layer,
        );
        let outer: Vec<(Bounds, Vec<Edge>)> = merged
            .iter()
            .map(Boundary::edges)
            .filter_map(|edges| Some((bounds(&edges)?, edges)))
            .collect();

        for shape in self.shapes(around_layer, &mut scan.unsupported) {
            let nearby: Vec<Edge> = outer
                .iter()
                .filter(|(bounds, _)| bounds_overlap(*bounds, shape.bounds))
                .flat_map(|(_, edges)| edges)
                .copied()
                .collect();
            let enclosures = enclosure::enclosures(&nearby, &shape.edges, self.max_scan_distance);
            scan.relations.extend(
                enclosures
                    .into_iter()
                    .map(|enclosure| (shape.index, enclosure)),
            );
        }
        scan.unsupported.sort_unstable();
        scan.unsupported.dedup();
        scan
    }

    fn within_reach(&self, a: &Shape, b: &Shape) -> bool {
        let reach = i64::from(self.max_scan_distance);
        let near = |a: (i32, i32), b: (i32, i32)| {
            i64::from(a.0) - i64::from(b.1) <= reach && i64::from(b.0) - i64::from(a.1) <= reach
        };
        near(a.bounds.0, b.bounds.0) && near(a.bounds.1, b.bounds.1)
    }

    fn shapes(&self, layer: i16, unsupported: &mut Vec<usize>) -> Vec<Shape<'a>> {
        let mut shapes = Vec::new();
        for (index, boundary) in self.cell.boundaries_on(layer) {
            let edges = boundary.edges();
            if edges.iter().any(|edge| edge.orientation().is_none()) {
                unsupported.push(index);
            } else if let Some(bounds) = bounds(&edges) {
                shapes.push(Shape {
                    index,
                    boundary,
                    bounds,
                    edges,
                });
            }
        }
        shapes
    }
}

type Bounds = ((i32, i32), (i32, i32));

fn bounds(edges: &[Edge]) -> Option<Bounds> {
    let range = |axis: fn(&Edge) -> i32| {
        let values = || edges.iter().map(axis);
        Some((values().min()?, values().max()?))
    };
    Some((range(|edge| edge.start.x)?, range(|edge| edge.start.y)?))
}

fn bounds_overlap(first: Bounds, second: Bounds) -> bool {
    let overlap = |a: (i32, i32), b: (i32, i32)| a.0 < b.1 && b.0 < a.1;
    overlap(first.0, second.0) && overlap(first.1, second.1)
}

fn unordered_edges(relation: &EdgeRelation) -> [[i32; 4]; 2] {
    let mut edges = [relation.first, relation.second]
        .map(|edge| [edge.start.x, edge.start.y, edge.end.x, edge.end.y]);
    edges.sort_unstable();
    edges
}

struct Shape<'a> {
    index: usize,
    boundary: &'a Boundary,
    bounds: Bounds,
    edges: Vec<Edge>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Nm, Point, Text};

    const DB_UNIT: f64 = 1e-9;

    fn boundary(layer: i16, points: &[(i32, i32)]) -> Element {
        Element::Boundary(Boundary {
            layer,
            coordinates: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ..Default::default()
        })
    }

    #[test]
    fn widths_come_from_the_requested_layer_with_their_element_index() {
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![
                Element::Text(Text::default()),
                boundary(9, &[(0, 0), (5, 0), (5, 20), (0, 20)]),
                boundary(11, &[(0, 0), (30, 0), (30, 7), (0, 7)]),
            ],
        };

        let scan = RelationScanner::new(&cell, Nm(100.), DB_UNIT).widths(9);
        let found: Vec<_> = scan
            .relations
            .iter()
            .map(|(index, width)| (*index, width.first.layer, width.distance))
            .collect();
        assert_eq!(found, [(1, 9, 5), (1, 9, 20)]);
        assert!(scan.unsupported.is_empty());
        assert_eq!(
            RelationScanner::new(&cell, Nm(100.), DB_UNIT).widths(10),
            Scan::default()
        );
    }

    #[test]
    fn widths_report_polygons_they_cannot_measure() {
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![boundary(9, &[(0, 0), (10, 0), (0, 10)])],
        };

        let scan = RelationScanner::new(&cell, Nm(100.), DB_UNIT).widths(9);
        assert!(scan.relations.is_empty());
        assert_eq!(scan.unsupported, [0]);
    }

    #[test]
    fn widths_skip_edges_beyond_the_max_scan_distance() {
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![boundary(9, &[(0, 0), (5, 0), (5, 20), (0, 20)])],
        };
        let distances = |max_scan_distance| -> Vec<i32> {
            RelationScanner::new(&cell, max_scan_distance, DB_UNIT)
                .widths(9)
                .relations
                .iter()
                .map(|(_, width)| width.distance)
                .collect()
        };

        assert_eq!(distances(Nm(20.)), [5, 20]);
        assert_eq!(distances(Nm(19.)), [5]);
        assert_eq!(distances(Nm(5.)), [5]);
        assert!(distances(Nm(4.)).is_empty());
    }

    fn rect(layer: i16, x0: i32, y0: i32, x1: i32, y1: i32) -> Element {
        boundary(layer, &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    fn spaces(elements: Vec<Element>, layers: (i16, i16)) -> Vec<((usize, usize), i32)> {
        let cell = Cell {
            name: "TOP".into(),
            elements,
        };
        RelationScanner::new(&cell, Nm(50.), DB_UNIT)
            .spaces(layers.0, layers.1)
            .relations
            .iter()
            .map(|(elements, space)| (*elements, space.distance))
            .collect()
    }

    #[test]
    fn spaces_measure_the_gap_between_polygons_once() {
        let same_layer = vec![rect(9, 0, 0, 10, 10), rect(9, 17, 5, 30, 20)];
        assert_eq!(spaces(same_layer, (9, 9)), [((0, 1), 7)]);

        let two_layers = || vec![rect(9, 0, 0, 10, 10), rect(1, 0, 14, 10, 20)];
        assert_eq!(spaces(two_layers(), (9, 1)), [((0, 1), 4)]);
        assert_eq!(spaces(two_layers(), (1, 9)), [((1, 0), 4)]);
        assert!(spaces(two_layers(), (9, 9)).is_empty());
    }

    #[test]
    fn spaces_inside_one_polygon_are_measured() {
        let u = [
            (0, 0),
            (30, 0),
            (30, 20),
            (18, 20),
            (18, 5),
            (10, 5),
            (10, 20),
            (0, 20),
        ];
        assert_eq!(spaces(vec![boundary(9, &u)], (9, 9)), [((0, 0), 8)]);
    }

    #[test]
    fn spaces_stop_at_the_nearest_polygon() {
        let row = vec![
            rect(9, 0, 0, 10, 10),
            rect(9, 15, 0, 20, 4),
            rect(9, 26, 0, 40, 10),
        ];
        assert_eq!(
            spaces(row, (9, 9)),
            [((0, 1), 5), ((0, 2), 16), ((1, 2), 6)]
        );
    }

    #[test]
    fn spaces_inside_a_hole_ignore_the_cut_leading_to_it() {
        let ring = combine(
            [&Boundary::rectangle(9, Point::new(0, 0), Point::new(60, 60)).unwrap()],
            [&Boundary::rectangle(9, Point::new(20, 20), Point::new(27, 29)).unwrap()],
            BooleanOperation::Not,
            9,
        );
        let ring = ring.into_iter().map(Element::Boundary);
        let outside = [rect(9, -5, 0, -2, 60)];
        assert_eq!(
            spaces(ring.chain(outside).collect(), (9, 9)),
            [((0, 1), 2), ((0, 0), 7), ((0, 0), 9)]
        );
    }

    #[test]
    fn spaces_between_overlapping_layers_are_reported_once() {
        let gates = vec![
            rect(9, 0, -10, 10, 30),
            rect(9, 25, -10, 35, 30),
            rect(100, 0, 0, 10, 20),
            rect(100, 25, 0, 35, 20),
        ];
        assert_eq!(spaces(gates.clone(), (9, 100)), [((0, 3), 15)]);
        assert_eq!(spaces(gates, (100, 9)), [((2, 1), 15)]);
    }

    #[test]
    fn spaces_skip_distant_touching_and_diagonal_neighbours() {
        let first = || rect(9, 0, 0, 10, 10);
        assert!(spaces(vec![first(), rect(9, 61, 0, 70, 10)], (9, 9)).is_empty());
        assert!(spaces(vec![first(), rect(9, 10, 0, 20, 10)], (9, 9)).is_empty());
        assert!(spaces(vec![first(), rect(9, 15, 15, 20, 20)], (9, 9)).is_empty());
    }

    #[test]
    fn spaces_skip_a_polygon_contained_in_the_other() {
        let u = boundary(
            1,
            &[
                (0, 0),
                (30, 0),
                (30, 20),
                (20, 20),
                (20, 5),
                (10, 5),
                (10, 20),
                (0, 20),
            ],
        );
        assert!(spaces(vec![u.clone(), rect(9, 2, 6, 8, 18)], (1, 9)).is_empty());
        assert!(spaces(vec![rect(9, 2, 6, 8, 18), u.clone()], (9, 1)).is_empty());
        assert_eq!(
            spaces(vec![u, rect(9, 12, 6, 18, 18)], (1, 9)),
            [((0, 1), 2), ((0, 1), 1), ((0, 1), 2)]
        );
    }

    fn extensions(elements: Vec<Element>, layers: (i16, i16)) -> Vec<((usize, usize), i32)> {
        let cell = Cell {
            name: "TOP".into(),
            elements,
        };
        RelationScanner::new(&cell, Nm(50.), DB_UNIT)
            .extensions(layers.0, layers.1)
            .relations
            .iter()
            .map(|(elements, extension)| (*elements, extension.distance))
            .collect()
    }

    #[test]
    fn extensions_measure_where_one_layer_crosses_out_of_the_other() {
        let gate = || vec![rect(9, 40, -6, 50, 28), rect(1, 0, 0, 100, 20)];
        assert_eq!(extensions(gate(), (9, 1)), [((0, 1), 6), ((0, 1), 8)]);
        assert_eq!(extensions(gate(), (1, 9)), [((1, 0), 50), ((1, 0), 40)]);
    }

    #[test]
    fn extensions_keep_flush_ends_but_not_ends_inside() {
        let gate = vec![rect(9, 40, 5, 50, 20), rect(1, 0, 0, 100, 20)];
        assert_eq!(extensions(gate, (9, 1)), [((0, 1), 0)]);
    }

    #[test]
    fn extensions_need_overlap_and_the_scan_distance() {
        let apart = vec![rect(9, 40, 25, 50, 30), rect(1, 0, 0, 100, 20)];
        assert!(extensions(apart, (9, 1)).is_empty());
        let touching = vec![rect(9, 40, 20, 50, 30), rect(1, 0, 0, 100, 20)];
        assert!(extensions(touching, (9, 1)).is_empty());
        let far = vec![rect(9, 40, 5, 50, 71), rect(1, 0, 0, 100, 20)];
        assert!(extensions(far, (9, 1)).is_empty());
    }

    #[test]
    fn extensions_stop_at_the_first_edge_of_each_arm() {
        let u = boundary(
            9,
            &[
                (0, 5),
                (30, 5),
                (30, 40),
                (20, 40),
                (20, 15),
                (10, 15),
                (10, 30),
                (0, 30),
            ],
        );
        let active = rect(1, -100, 0, 100, 20);
        assert_eq!(
            extensions(vec![u, active], (9, 1)),
            [((0, 1), 10), ((0, 1), 20)]
        );
    }

    #[test]
    fn extensions_ignore_the_gap_between_two_arms() {
        let u = boundary(
            1,
            &[
                (0, 0),
                (90, 0),
                (90, 30),
                (0, 30),
                (0, 20),
                (80, 20),
                (80, 10),
                (0, 10),
            ],
        );
        let gate = rect(9, 40, -5, 50, 37);
        assert_eq!(
            extensions(vec![gate, u], (9, 1)),
            [((0, 1), 5), ((0, 1), 7)]
        );
    }

    fn enclosures(elements: Vec<Element>) -> Vec<(usize, i32)> {
        let cell = Cell {
            name: "TOP".into(),
            elements,
        };
        let mut found: Vec<_> = RelationScanner::new(&cell, Nm(50.), DB_UNIT)
            .enclosures(11, 10)
            .relations
            .iter()
            .map(|(element, enclosure)| (*element, enclosure.distance))
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn enclosures_measure_every_side_of_the_inner_polygon() {
        let contact = || rect(10, 0, 0, 10, 10);
        assert_eq!(
            enclosures(vec![rect(11, -1, -2, 13, 14), contact()]),
            [(1, 1), (1, 2), (1, 3), (1, 4)]
        );
        assert_eq!(
            enclosures(vec![rect(11, 0, -2, 200, 14), contact()]),
            [(1, 0), (1, 2), (1, 4)]
        );
    }

    #[test]
    fn enclosures_are_negative_where_the_inner_polygon_sticks_out() {
        let contact = rect(10, 0, 0, 10, 10);
        assert_eq!(
            enclosures(vec![rect(11, -5, -5, 7, 15), contact]),
            [(1, -3), (1, 5), (1, 5), (1, 5)]
        );
    }

    #[test]
    fn enclosures_skip_polygons_without_shared_area() {
        let contact = || rect(10, 0, 0, 10, 10);
        assert!(enclosures(vec![contact()]).is_empty());
        assert!(enclosures(vec![rect(11, 20, 0, 30, 10), contact()]).is_empty());
        assert!(enclosures(vec![rect(11, 10, 0, 30, 10), contact()]).is_empty());
    }

    #[test]
    fn enclosures_merge_the_outer_layer() {
        let contact = rect(10, 0, 0, 10, 10);
        assert_eq!(
            enclosures(vec![
                rect(11, -5, -5, 4, 15),
                rect(11, 4, -5, 15, 15),
                contact
            ]),
            [(2, 5), (2, 5), (2, 5), (2, 5)]
        );
    }

    #[test]
    fn enclosures_report_a_gap_inside_the_inner_polygon() {
        let contact = rect(10, 0, 0, 10, 10);
        let found = enclosures(vec![
            rect(11, -5, -5, 4, 15),
            rect(11, 6, -5, 15, 15),
            contact,
        ]);
        assert!(found.iter().any(|&(_, distance)| distance < 0), "{found:?}");
    }

    #[test]
    fn enclosure_rules_fail_flush_and_uncovered_sides() {
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![rect(11, 0, -5, 7, 15), rect(10, 0, 0, 10, 10)],
        };
        let rule = crate::Rule::enclosure("E", 11, 10, Nm(5.), DB_UNIT);
        let mut failed: Vec<_> = RelationScanner::new(&cell, Nm(5.), DB_UNIT)
            .enclosures(11, 10)
            .relations
            .iter()
            .filter(|(_, enclosure)| !rule.check(enclosure))
            .map(|(_, enclosure)| enclosure.distance)
            .collect();
        failed.sort_unstable();
        assert_eq!(failed, [-3, 0]);
    }

    fn overlaps(first: Element, second: Element) -> Vec<i32> {
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![first, second],
        };
        let measure = |layers: (i16, i16)| {
            let scan = RelationScanner::new(&cell, Nm(50.), DB_UNIT).overlaps(layers.0, layers.1);
            let mut distances: Vec<_> = scan.relations.iter().map(|(_, o)| o.distance).collect();
            distances.sort_unstable();
            distances
        };
        let found = measure((9, 1));
        assert_eq!(found, measure((1, 9)));
        found
    }

    #[test]
    fn overlaps_measure_how_deep_two_polygons_go_into_each_other() {
        let first = || rect(9, 0, 0, 20, 10);
        assert_eq!(overlaps(first(), rect(1, 13, -5, 40, 15)), [7]);
        assert_eq!(overlaps(first(), rect(1, 13, 6, 40, 30)), [4, 7]);
        assert_eq!(overlaps(first(), rect(1, -5, 7, 25, 30)), [3]);
    }

    #[test]
    fn overlaps_skip_contained_crossing_touching_and_distant_polygons() {
        let first = || rect(9, 0, 0, 20, 10);
        for second in [
            rect(1, 5, 2, 15, 8),
            rect(1, 0, 0, 10, 10),
            rect(1, 5, -10, 15, 20),
            rect(1, 20, 0, 30, 10),
            rect(1, 30, 0, 40, 10),
        ] {
            assert!(overlaps(first(), second).is_empty());
        }
        assert!(overlaps(rect(9, 0, 0, 100, 10), rect(1, 49, -5, 200, 15)).is_empty());
    }

    #[test]
    fn overlaps_measure_each_arm() {
        let u = boundary(
            9,
            &[
                (0, 0),
                (30, 0),
                (30, 20),
                (20, 20),
                (20, 5),
                (10, 5),
                (10, 25),
                (0, 25),
            ],
        );
        assert_eq!(overlaps(u, rect(1, -5, 12, 35, 60)), [8, 13]);
    }

    #[test]
    fn full_overlaps_report_contained_and_crossing_polygons_once() {
        let measure = |second: Element| -> Vec<i32> {
            let cell = Cell {
                name: "TOP".into(),
                elements: vec![rect(9, 0, 0, 20, 10), second],
            };
            let scan = RelationScanner::new(&cell, Nm(500.), DB_UNIT).full_overlaps(9, 1);
            scan.relations.iter().map(|(_, o)| o.distance).collect()
        };
        assert_eq!(measure(rect(1, 5, 2, 15, 8)), [8]);
        assert_eq!(measure(rect(1, 0, 0, 20, 10)), [10]);
        assert_eq!(measure(rect(1, 5, -10, 15, 20)), [15]);
        assert!(measure(rect(1, 13, 6, 40, 30)).is_empty());
        assert!(measure(rect(1, 20, 0, 30, 10)).is_empty());
        assert!(measure(rect(1, 30, 0, 40, 10)).is_empty());
    }

    fn wide_spaces(elements: Vec<Element>) -> Vec<((usize, usize), i32, i32)> {
        let cell = Cell {
            name: "TOP".into(),
            elements,
        };
        let wide = Wide {
            wider_than: 90,
            longer_than: 900,
        };
        RelationScanner::new(&cell, Nm(89.), DB_UNIT)
            .wide_spaces(11, wide)
            .relations
            .iter()
            .map(|(elements, space)| {
                let [a, b, ..] = space.region();
                (
                    *elements,
                    space.distance,
                    (a.x - b.x).abs() + (a.y - b.y).abs(),
                )
            })
            .collect()
    }

    #[test]
    fn wide_spaces_need_metal_that_is_wide_and_long() {
        let near = || rect(11, 0, 170, 1000, 270);
        assert_eq!(
            wide_spaces(vec![rect(11, 0, 0, 1000, 100), near()]),
            [((0, 1), 70, 1000)]
        );
        assert_eq!(
            wide_spaces(vec![near(), rect(11, 0, 0, 1000, 100)]),
            [((1, 0), 70, 1000)]
        );
        assert!(wide_spaces(vec![rect(11, 0, 10, 1000, 100), near()]).is_empty());
        assert!(wide_spaces(vec![rect(11, 0, 0, 900, 100), near()]).is_empty());
        assert!(wide_spaces(vec![rect(11, 0, 80, 1000, 100), near()]).is_empty());
    }

    #[test]
    fn wide_spaces_ignore_narrow_parts_of_wide_metal() {
        let comb = boundary(
            11,
            &[
                (0, 0),
                (1000, 0),
                (1000, 100),
                (560, 100),
                (560, 120),
                (500, 120),
                (500, 100),
                (0, 100),
            ],
        );
        let found = wide_spaces(vec![comb, rect(11, 0, 185, 1000, 285)]);
        assert_eq!(found, [((0, 1), 85, 440), ((0, 1), 85, 500)]);
    }

    #[test]
    fn wide_spaces_merge_touching_metal() {
        let found = wide_spaces(vec![
            rect(11, 0, 0, 500, 100),
            rect(11, 500, 0, 1000, 100),
            rect(11, 0, 170, 1000, 270),
        ]);
        assert_eq!(found, [((0, 2), 70, 1000)]);
    }
}
