use gds::{Element, Point};

pub struct HistoryEntry {
    pub cell: String,
    pub action: Action,
}

pub enum Action {
    AddElement {
        index: usize,
    },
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
