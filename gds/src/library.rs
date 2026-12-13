use crate::cell::Cell;

#[derive(Debug, Default, Clone)]
pub struct Library {
    pub version: i16,
    pub name: String,
    pub user_unit: f64,
    pub db_unit: f64,
    pub cells: Vec<Cell>,
}
