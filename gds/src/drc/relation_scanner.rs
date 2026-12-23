use std::collections::HashSet;

use super::EdgeRelation;
use crate::{Boundary, Cell, Edge, IntoDbUnits, extension, space};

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
        let other =
            (first_layer != second_layer).then(|| self.shapes(second_layer, &mut scan.unsupported));

        let mut seen = HashSet::new();
        for (position, a) in first.iter().enumerate() {
            let candidates = match &other {
                Some(second) => second.as_slice(),
                None => &first[position + 1..],
            };
            for b in candidates {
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

    pub fn extensions(&self, layer: i16, past_layer: i16) -> Scan<(usize, usize)> {
        let mut scan = Scan::default();
        let first = self.shapes(layer, &mut scan.unsupported);
        let other = (layer != past_layer).then(|| self.shapes(past_layer, &mut scan.unsupported));
        let second = other.as_deref().unwrap_or(&first);

        for a in &first {
            for b in second.iter().filter(|b| b.index != a.index) {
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

    fn shapes(&self, layer: i16, unsupported: &mut Vec<usize>) -> Vec<Shape<'a>> {
        let mut shapes = Vec::new();
        for (index, boundary) in self.cell.boundaries_on(layer) {
            let edges = boundary.edges();
            if edges.iter().any(|edge| edge.orientation().is_none()) {
                unsupported.push(index);
            } else {
                shapes.push(Shape {
                    index,
                    boundary,
                    edges,
                });
            }
        }
        shapes
    }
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
}
