use std::collections::BTreeSet;

use crate::{
    element::{Boundary, Element},
    library::Rect,
    point::Point,
};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cell {
    pub name: String,
    pub elements: Vec<Element>,
}

impl Cell {
    pub fn layers(&self) -> BTreeSet<i16> {
        self.elements
            .iter()
            .filter_map(|element| match element {
                Element::Boundary(boundary) => Some(boundary.layer),
                Element::Path(path) => Some(path.layer),
                Element::Text(text) => Some(text.layer),
                Element::SRef(_) => None,
            })
            .collect()
    }

    pub fn boundaries_on(&self, layer: i16) -> impl Iterator<Item = (usize, &Boundary)> {
        self.elements
            .iter()
            .enumerate()
            .filter_map(move |(i, element)| match element {
                Element::Boundary(boundary) if boundary.layer == layer => Some((i, boundary)),
                _ => None,
            })
    }

    pub fn boundaries_at(&self, p: Point) -> impl Iterator<Item = (usize, &Boundary)> {
        self.elements
            .iter()
            .enumerate()
            .filter_map(move |(i, element)| match element {
                Element::Boundary(boundary) if boundary.contains(p) => Some((i, boundary)),
                _ => None,
            })
    }

    pub fn boundaries_inside(&self, area: &Rect) -> impl Iterator<Item = (usize, &Boundary)> {
        let is_inside = |p: &Point| {
            (area.min.x..=area.max.x).contains(&p.x) && (area.min.y..=area.max.y).contains(&p.y)
        };
        self.elements
            .iter()
            .enumerate()
            .filter_map(move |(i, element)| match element {
                Element::Boundary(boundary) if boundary.coordinates.iter().all(is_inside) => {
                    Some((i, boundary))
                }
                _ => None,
            })
    }

    pub fn smallest_boundary_at(
        &self,
        p: Point,
        accepts: impl Fn(&Boundary) -> bool,
    ) -> Option<usize> {
        self.boundaries_at(p)
            .filter(|(_, boundary)| accepts(boundary))
            .min_by_key(|(_, boundary)| boundary.area())
            .map(|(i, _)| i)
    }

    pub fn translate_elements(&mut self, indices: impl IntoIterator<Item = usize>, offset: Point) {
        for i in indices {
            if let Some(element) = self.elements.get_mut(i) {
                element.translate(offset);
            }
        }
    }

    pub fn remove_element(&mut self, index: usize) -> Element {
        self.elements.remove(index)
    }

    pub fn remove_elements(&mut self, indices: impl IntoIterator<Item = usize>) -> Vec<Element> {
        let mut indices: Vec<usize> = indices.into_iter().collect();
        indices.sort_unstable_by(|a, b| b.cmp(a));
        indices.dedup();
        indices.retain(|&i| i < self.elements.len());
        indices
            .into_iter()
            .map(|i| self.elements.remove(i))
            .collect()
    }

    pub fn add_element(&mut self, index: usize, element: Element) {
        self.elements.insert(index, element);
    }

    pub fn add_elements(
        &mut self,
        indices: impl IntoIterator<Item = usize>,
        elements: impl IntoIterator<Item = Element>,
    ) {
        let mut pairs: Vec<(usize, Element)> = indices.into_iter().zip(elements).collect();
        pairs.sort_by_key(|(index, _)| *index);
        for (index, element) in pairs {
            self.elements.insert(index, element);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::Text;

    fn rect(layer: i16, x0: i32, y0: i32, x1: i32, y1: i32) -> Element {
        Element::Boundary(Boundary {
            layer,
            coordinates: vec![
                Point::new(x0, y0),
                Point::new(x1, y0),
                Point::new(x1, y1),
                Point::new(x0, y1),
            ],
            ..Default::default()
        })
    }

    fn cell(elements: Vec<Element>) -> Cell {
        Cell {
            name: "TOP".into(),
            elements,
        }
    }

    #[test]
    fn boundaries_at_returns_only_containing_boundaries() {
        let cell = cell(vec![
            rect(1, 0, 0, 100, 100),
            text("label"),
            rect(2, 200, 200, 300, 300),
            rect(3, 10, 10, 20, 20),
        ]);

        let hits: Vec<usize> = cell
            .boundaries_at(Point::new(15, 15))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(hits, vec![0, 3]);
    }

    #[test]
    fn boundaries_inside_are_completely_covered_by_the_area() {
        let cell = cell(vec![
            rect(1, 0, 0, 10, 10),
            text("label"),
            rect(2, 5, 5, 30, 10),
            rect(3, 0, 5, 20, 20),
        ]);
        let area = Rect {
            min: Point::new(0, 0),
            max: Point::new(20, 20),
        };
        let found: Vec<usize> = cell.boundaries_inside(&area).map(|(i, _)| i).collect();
        assert_eq!(found, [0, 3]);
    }

    #[test]
    fn boundaries_on_returns_only_boundaries_of_the_layer() {
        let cell = cell(vec![
            rect(1, 0, 0, 10, 10),
            Element::Text(Text {
                layer: 1,
                ..Default::default()
            }),
            rect(2, 0, 0, 10, 10),
            rect(1, 20, 0, 30, 10),
        ]);

        let found: Vec<(usize, i16)> = cell
            .boundaries_on(1)
            .map(|(i, boundary)| (i, boundary.layer))
            .collect();
        assert_eq!(found, vec![(0, 1), (3, 1)]);
        assert_eq!(cell.boundaries_on(9).count(), 0);
    }

    #[test]
    fn smallest_boundary_at_prefers_smallest_area() {
        let cell = cell(vec![rect(1, 0, 0, 100, 100), rect(2, 10, 10, 20, 20)]);
        assert_eq!(
            cell.smallest_boundary_at(Point::new(15, 15), |_| true),
            Some(1)
        );
        assert_eq!(
            cell.smallest_boundary_at(Point::new(50, 50), |_| true),
            Some(0)
        );
    }

    #[test]
    fn smallest_boundary_at_breaks_ties_by_lowest_index() {
        let cell = cell(vec![rect(1, 0, 0, 10, 10), rect(2, 0, 0, 10, 10)]);
        assert_eq!(
            cell.smallest_boundary_at(Point::new(5, 5), |_| true),
            Some(0)
        );
    }

    #[test]
    fn translate_elements_moves_only_given_indices() {
        let mut cell = cell(vec![rect(1, 0, 0, 10, 10), rect(2, 0, 0, 10, 10)]);
        cell.translate_elements([1, 7], Point::new(100, 0));
        assert_eq!(
            cell.smallest_boundary_at(Point::new(5, 5), |_| true),
            Some(0)
        );
        assert_eq!(
            cell.smallest_boundary_at(Point::new(105, 5), |_| true),
            Some(1)
        );
    }

    #[test]
    fn smallest_boundary_at_skips_rejected_boundaries() {
        let cell = cell(vec![rect(1, 0, 0, 100, 100), rect(2, 10, 10, 20, 20)]);
        assert_eq!(
            cell.smallest_boundary_at(Point::new(15, 15), |b| b.layer != 2),
            Some(0)
        );
    }

    #[test]
    fn smallest_boundary_at_misses_empty_space() {
        let cell = cell(vec![rect(1, 0, 0, 10, 10)]);
        assert_eq!(
            cell.smallest_boundary_at(Point::new(50, 50), |_| true),
            None
        );
    }

    fn text(name: &str) -> Element {
        Element::Text(Text {
            text: name.into(),
            ..Default::default()
        })
    }

    #[test]
    fn removing_then_adding_restores_original_order() {
        let original: Vec<Element> = ["a", "b", "c", "d", "e"].map(text).to_vec();
        let mut cell = Cell {
            name: "TOP".into(),
            elements: original.clone(),
        };

        let mut indices = vec![3, 1];
        indices.sort_unstable_by(|a, b| b.cmp(a));
        let removed = cell.remove_elements(indices.clone());
        cell.add_elements(indices, removed);

        assert_eq!(cell.elements, original);
    }
}
