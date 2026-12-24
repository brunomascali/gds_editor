use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{Cell, Element, Library, Point, SRef};

struct Expander<'a> {
    cells: HashMap<&'a str, &'a Cell>,
    contents: HashMap<&'a str, Rc<Vec<Element>>>,
    open: Vec<&'a str>,
}

impl Library {
    pub fn expanded(&self, name: &str) -> Option<Cell> {
        let mut cells = HashMap::new();
        for cell in &self.cells {
            cells.entry(cell.name.as_str()).or_insert(cell);
        }
        let cell = *cells.get(name)?;
        let mut expander = Expander {
            cells,
            contents: HashMap::new(),
            open: vec![&cell.name],
        };
        let mut expanded = cell.clone();
        for element in &cell.elements {
            expander.add_shapes(element, &mut expanded.elements);
        }
        Some(expanded)
    }

    pub fn top_cell(&self) -> Option<&Cell> {
        let references = |cell: &'_ Cell| -> Vec<String> {
            cell.elements
                .iter()
                .filter_map(|element| match element {
                    Element::SRef(sref) => Some(sref.cell.clone()),
                    _ => None,
                })
                .collect()
        };
        let used: HashSet<String> = self.cells.iter().flat_map(references).collect();
        self.cells
            .iter()
            .find(|cell| !used.contains(&cell.name) && !references(cell).is_empty())
            .or(self.cells.first())
    }
}

impl<'a> Expander<'a> {
    fn add_shapes(&mut self, element: &'a Element, shapes: &mut Vec<Element>) {
        match element {
            Element::Boundary(_) | Element::Text(_) => {}
            Element::Path(path) => shapes.extend(path.outline().map(Element::Boundary)),
            Element::SRef(sref) => {
                let contents = self.contents(&sref.cell);
                for position in sref.positions() {
                    shapes.extend(contents.iter().map(|shape| sref.placed(shape, position)));
                }
            }
        }
    }

    fn contents(&mut self, name: &'a str) -> Rc<Vec<Element>> {
        if let Some(contents) = self.contents.get(name) {
            return contents.clone();
        }
        let Some(&cell) = self.cells.get(name) else {
            return Rc::default();
        };
        if self.open.contains(&name) {
            return Rc::default();
        }

        self.open.push(name);
        let mut shapes = vec![];
        for element in &cell.elements {
            if matches!(element, Element::Boundary(_) | Element::Text(_)) {
                shapes.push(element.clone());
            }
            self.add_shapes(element, &mut shapes);
        }
        self.open.pop();

        let shapes = Rc::new(shapes);
        self.contents.insert(name, shapes.clone());
        shapes
    }
}

impl SRef {
    fn placed(&self, shape: &Element, position: Point) -> Element {
        let place = |p: Point| self.transform.apply(p) + position;
        let mut shape = shape.clone();
        match &mut shape {
            Element::Boundary(boundary) => {
                for p in &mut boundary.coordinates {
                    *p = place(*p);
                }
            }
            Element::Text(text) => {
                text.position = place(text.position);
                text.transform.magnification *= self.transform.magnification;
            }
            Element::Path(_) | Element::SRef(_) => {}
        }
        shape
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Array, Boundary, Path, Rect, Transform};

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Element {
        let rectangle = Boundary::rectangle(11, Point::new(x0, y0), Point::new(x1, y1));
        Element::Boundary(rectangle.unwrap())
    }

    fn sref(cell: &str, x: i32, y: i32) -> SRef {
        SRef {
            cell: cell.into(),
            position: Point::new(x, y),
            ..Default::default()
        }
    }

    fn library(cells: Vec<(&str, Vec<Element>)>) -> Library {
        Library {
            cells: cells
                .into_iter()
                .map(|(name, elements)| Cell {
                    name: name.into(),
                    elements,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn boxes(library: &Library, name: &str) -> Vec<(i32, i32, i32, i32)> {
        let cell = library.expanded(name).unwrap();
        cell.elements
            .iter()
            .filter_map(|element| match element {
                Element::Boundary(boundary) => Rect::around(boundary.coordinates.iter().copied()),
                _ => None,
            })
            .map(|bounds| (bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y))
            .collect()
    }

    #[test]
    fn own_elements_keep_their_index() {
        let library = library(vec![
            ("INV", vec![rect(0, 0, 10, 20)]),
            (
                "TOP",
                vec![Element::SRef(sref("INV", 100, 0)), rect(0, 0, 5, 5)],
            ),
        ]);
        let expanded = library.expanded("TOP").unwrap();
        assert_eq!(expanded.elements[..2], library.cells[1].elements);
        assert_eq!(expanded.elements[2..], [rect(100, 0, 110, 20)]);
        assert_eq!(library.expanded("MISSING"), None);
    }

    #[test]
    fn references_nest_with_their_transforms() {
        let mirrored = SRef {
            transform: Transform {
                mirrored: true,
                ..Default::default()
            },
            ..sref("INV", 100, 50)
        };
        let turned = SRef {
            transform: Transform {
                angle: 90.,
                ..Default::default()
            },
            ..sref("PAIR", 1000, 0)
        };
        let library = library(vec![
            ("INV", vec![rect(0, 0, 10, 20)]),
            (
                "PAIR",
                vec![Element::SRef(sref("INV", 0, 0)), Element::SRef(mirrored)],
            ),
            ("TOP", vec![Element::SRef(turned)]),
        ]);
        assert_eq!(
            boxes(&library, "PAIR"),
            [(0, 0, 10, 20), (100, 30, 110, 50)]
        );
        assert_eq!(
            boxes(&library, "TOP"),
            [(980, 0, 1000, 10), (950, 100, 970, 110)]
        );
    }

    #[test]
    fn arrays_repeat_the_cell_in_columns_and_rows() {
        let array = SRef {
            array: Some(Array {
                columns: 3,
                rows: 2,
                column_span: Point::new(300, 0),
                row_span: Point::new(0, 100),
            }),
            ..sref("BIT", 10, 20)
        };
        let library = library(vec![
            ("BIT", vec![rect(0, 0, 5, 5)]),
            ("TOP", vec![Element::SRef(array)]),
        ]);
        let corners: Vec<_> = boxes(&library, "TOP").iter().map(|b| (b.0, b.1)).collect();
        assert_eq!(
            corners,
            [
                (10, 20),
                (110, 20),
                (210, 20),
                (10, 70),
                (110, 70),
                (210, 70)
            ]
        );
    }

    #[test]
    fn paths_become_polygons_at_every_level() {
        let wire = Element::Path(Path {
            layer: 13,
            width: 10,
            coordinates: vec![Point::new(0, 0), Point::new(50, 0)],
            ..Default::default()
        });
        let library = library(vec![
            ("WIRE", vec![wire.clone()]),
            ("TOP", vec![wire, Element::SRef(sref("WIRE", 0, 100))]),
        ]);
        assert_eq!(boxes(&library, "TOP"), [(0, -5, 50, 5), (0, 95, 50, 105)]);
    }

    #[test]
    fn missing_cells_and_loops_are_skipped() {
        let library = library(vec![
            ("A", vec![rect(0, 0, 1, 1), Element::SRef(sref("B", 10, 0))]),
            (
                "B",
                vec![
                    rect(0, 0, 2, 2),
                    Element::SRef(sref("A", 10, 0)),
                    Element::SRef(sref("GONE", 0, 0)),
                ],
            ),
        ]);
        assert_eq!(boxes(&library, "A"), [(0, 0, 1, 1), (10, 0, 12, 2)]);
    }

    #[test]
    fn the_top_cell_uses_others_and_is_not_used() {
        let inv = ("INV", vec![rect(0, 0, 1, 1)]);
        let block = ("BLOCK", vec![Element::SRef(sref("INV", 0, 0))]);
        let top = ("TOP", vec![Element::SRef(sref("BLOCK", 0, 0))]);
        let name = |library: Library| library.top_cell().map(|cell| cell.name.clone());
        assert_eq!(
            name(library(vec![inv.clone(), block, top])).as_deref(),
            Some("TOP")
        );
        let other = ("NAND", vec![]);
        assert_eq!(name(library(vec![inv, other])).as_deref(), Some("INV"));
        assert_eq!(name(library(vec![])), None);
    }
}
