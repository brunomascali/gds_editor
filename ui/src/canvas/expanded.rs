use std::{cell::OnceCell, sync::Arc};

use gds::{Cell, Edge, Element, Library};

pub struct Expanded {
    pub cell: Arc<Cell>,
    edges: OnceCell<Vec<Edge>>,
}

impl Expanded {
    pub fn new(library: &Library, name: &str) -> Self {
        Self {
            cell: Arc::new(library.expanded(name).unwrap_or_default()),
            edges: OnceCell::new(),
        }
    }

    pub fn edges(&self) -> &[Edge] {
        self.edges.get_or_init(|| {
            self.cell
                .elements
                .iter()
                .filter_map(|element| match element {
                    Element::Boundary(boundary) => Some(boundary.edges()),
                    _ => None,
                })
                .flatten()
                .collect()
        })
    }
}
