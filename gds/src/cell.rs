use std::collections::BTreeSet;

use crate::element::Element;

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
                Element::SRef(_) | Element::Text(_) => None,
            })
            .collect()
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
