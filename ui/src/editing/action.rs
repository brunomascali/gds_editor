use gds::{Element, Point, Replacement};

use crate::editing::ruler::Ruler;

#[derive(Debug)]
pub enum HistoryEntry {
    Edit { cell: String, action: Action },
    Rulers(Vec<Ruler>),
}

#[derive(Debug)]
pub enum Action {
    Restore(Replacement),
    Replace {
        indices: Vec<usize>,
        elements: Vec<Element>,
    },
    Move {
        indices: Vec<usize>,
        offset: Point,
    },
}

impl Action {
    pub fn apply(self, cell: &mut gds::Cell) -> Self {
        match self {
            Self::Restore(replacement) => {
                let indices = replacement.indices.clone();
                let elements = cell.restore(replacement);
                Self::Replace { indices, elements }
            }
            Self::Replace { indices, elements } => Self::Restore(cell.replace(indices, elements)),
            Self::Move { indices, offset } => {
                cell.translate_elements(indices.iter().copied(), offset);
                Self::Move {
                    indices,
                    offset: Point::default() - offset,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gds::{Boundary, Cell};

    fn square(x: i32) -> Boundary {
        Boundary::rectangle(11, Point::new(x, 0), Point::new(x + 10, 10)).unwrap()
    }

    #[test]
    fn applying_an_action_returns_the_one_that_reverts_it() {
        let before = Cell {
            name: "TOP".into(),
            elements: [0, 20, 40].map(square).map(Element::from).to_vec(),
        };
        let replace = |indices, elements| Action::Replace { indices, elements };
        for action in [
            replace(vec![2, 0], vec![]),
            replace(vec![], vec![square(100).into()]),
            replace(vec![1], vec![square(60).into(), square(80).into()]),
            Action::Move {
                indices: vec![0, 2],
                offset: Point::new(5, -5),
            },
        ] {
            let mut cell = before.clone();
            let undo = action.apply(&mut cell);
            let after = cell.clone();
            assert_ne!(after, before);
            let redo = undo.apply(&mut cell);
            assert_eq!(cell, before);
            let undo = redo.apply(&mut cell);
            assert_eq!(cell, after);
            undo.apply(&mut cell);
            assert_eq!(cell, before);
        }
    }
}
