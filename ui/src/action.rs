use gds::{Element, Point};

pub enum Action {
    DeleteElement {
        index: usize,
        element: Element,
    },
    DeleteElements {
        indices: Vec<usize>,
        elements: Vec<Element>,
    },
    MoveElements {
        indices: Vec<usize>,
        offset: Point,
    },
}
