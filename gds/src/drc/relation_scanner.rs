use super::EdgeRelation;
use crate::{Boundary, Cell, Edge, IntoDbUnits, space};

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
                scan.relations
                    .extend(spaces.into_iter().map(|space| ((a.index, b.index), space)));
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
}
