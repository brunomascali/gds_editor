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
        let cell = self.expanded(name).unwrap_or_default();
        let points = cell.elements.iter().flat_map(|element| match element {
            Element::Boundary(boundary) => boundary.coordinates.as_slice(),
            _ => &[],
        });
        Rect::around(points.copied()).unwrap_or_default()
    }
}

impl Rect {
    pub fn around(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        points
            .into_iter()
            .map(|point| Self {
                min: point,
                max: point,
            })
            .reduce(|a, b| Self {
                min: Point::new(min(a.min.x, b.min.x), min(a.min.y, b.min.y)),
                max: Point::new(max(a.max.x, b.max.x), max(a.max.y, b.max.y)),
            })
    }
}
