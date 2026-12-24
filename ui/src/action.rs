use gds::{Element, Point, Replacement};

use crate::ruler::Ruler;

pub enum HistoryEntry {
    Edit { cell: String, action: Action },
    RulerAdded,
    RulersCleared(Vec<Ruler>),
}

pub enum Action {
    Replace(Replacement),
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
