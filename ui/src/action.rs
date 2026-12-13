use gds::Element;

pub enum Action {
    DeleteElement {
        index: usize,
        element: Element,
    },
    DeleteElements {
        indices: Vec<usize>,
        elements: Vec<Element>,
    },
}
