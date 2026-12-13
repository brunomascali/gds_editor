use crate::element::Element;

#[derive(Debug, Default, Clone)]
pub struct Cell {
    pub name: String,
    pub elements: Vec<Element>,
}
