use crate::{path_type::PathType, point::Point};

#[derive(Debug, Default, Clone)]
pub struct Boundary {
    pub layer: i16,
    pub datatype: i16,
    pub coordinates: Vec<Point>,
}

#[derive(Debug, Default, Clone)]
pub struct SRef {
    pub cell: String,
    pub position: Point,
}

#[derive(Debug, Default, Clone)]
pub struct Path {
    pub layer: i16,
    pub datatype: i16,
    pub path_type: PathType,
    pub width: i32,
    pub coordinates: Vec<Point>,
}

#[derive(Debug, Clone)]
pub struct Text {
    pub text: String,
    pub position: Point,
    pub text_type: i16,
    pub magnification: f64,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            text: String::new(),
            position: Point::default(),
            text_type: 0,
            magnification: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Element {
    Boundary(Boundary),
    Path(Path),
    SRef(SRef),
    Text(Text),
}
