use std::cmp::{max, min};

use crate::{Element, Point, cell::Cell};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Library {
    pub version: i16,
    pub name: String,
    pub user_unit: f64,
    pub db_unit: f64,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Rect {
    pub min: Point,
    pub max: Point,
}

impl Library {
    pub fn cell(&self, name: &str) -> Option<&Cell> {
        self.cells.iter().find(|c| c.name == name)
    }

    pub fn cell_mut(&mut self, name: &str) -> Option<&mut Cell> {
        self.cells.iter_mut().find(|c| c.name == name)
    }

    pub fn cell_extents(&self, name: &str) -> Rect {
        let mut rect = Rect::default();

        match self.cell(name) {
            Some(cell) => {
                for element in &cell.elements {
                    match element {
                        Element::Boundary(boundary) => {
                            for Point { x, y } in &boundary.coordinates {
                                rect.min.x = min(rect.min.x, *x);
                                rect.min.y = min(rect.min.y, *y);
                                rect.max.x = max(rect.max.x, *x);
                                rect.max.y = max(rect.max.y, *y);
                            }
                        }
                        Element::Path(path) => {
                            for Point { x, y } in &path.coordinates {
                                rect.min.x = min(rect.min.x, *x);
                                rect.min.y = min(rect.min.y, *y);
                                rect.max.x = max(rect.max.x, *x);
                                rect.max.y = max(rect.max.y, *y);
                            }
                        }
                        _ => {}
                    }
                }
            }
            None => {}
        }
        rect
    }
}
