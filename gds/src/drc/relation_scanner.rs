use super::EdgeRelation;
use crate::{Cell, IntoDbUnits};

pub struct RelationScanner<'a> {
    cell: &'a Cell,
    max_scan_distance: i32,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Scan {
    pub relations: Vec<(usize, EdgeRelation)>,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Boundary, Element, Nm, Point, Text};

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
}
