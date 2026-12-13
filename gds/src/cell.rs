use crate::element::Element;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cell {
    pub name: String,
    pub elements: Vec<Element>,
}

impl Cell {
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
        for (index, element) in indices.into_iter().zip(elements) {
            self.elements.insert(index, element);
        }
    }
}
