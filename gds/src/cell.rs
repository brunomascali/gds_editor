use crate::element::GDSIIElement;

#[derive(Debug, Clone)]
pub struct GDSIICell {
    pub name: String,
    pub elements: Vec<GDSIIElement>,
}

impl GDSIICell {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            elements: vec![],
        }
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn add_element(&mut self, element: GDSIIElement) {
        self.elements.push(element);
    }
}
