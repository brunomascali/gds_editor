use gds::{Element, Point, Replacement};

pub struct HistoryEntry {
    pub cell: String,
    pub action: Action,
}

pub enum Action {
    Draw(Replacement),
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
