use crate::cell::GDSIICell;

#[derive(Debug, Clone)]
pub struct GDSIILibrary {
    pub name: String,
    pub user_unit: f64,
    pub db_unit: f64,
    pub cells: Vec<GDSIICell>,
}

impl GDSIILibrary {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            user_unit: 0.0,
            db_unit: 0.0,
            cells: vec![],
        }
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn set_user_unit(&mut self, user_unit: f64) {
        self.user_unit = user_unit;
    }

    pub fn set_db_unit(&mut self, db_unit: f64) {
        self.db_unit = db_unit;
    }

    pub fn add_cell(&mut self, cell: GDSIICell) {
        self.cells.push(cell);
    }
}
