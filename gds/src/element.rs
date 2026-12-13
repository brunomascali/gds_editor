use crate::{path_type::PathType, point::Point};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Boundary {
    pub layer: i16,
    pub datatype: i16,
    pub coordinates: Vec<Point>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SRef {
    pub cell: String,
    pub position: Point,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Path {
    pub layer: i16,
    pub datatype: i16,
    pub path_type: PathType,
    pub width: i32,
    pub coordinates: Vec<Point>,
}

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Boundary(Boundary),
    Path(Path),
    SRef(SRef),
    Text(Text),
}

impl Boundary {
    pub fn contains(&self, p: Point) -> bool {
        let pts = &self.coordinates;
        if pts.len() < 3 {
            return false;
        }

        let mut inside = false;
        let mut j = pts.len() - 1;
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[j]);

            if (a.y > p.y) != (b.y > p.y) {
                let cross_x =
                    a.x as i64 + (p.y - a.y) as i64 * (b.x - a.x) as i64 / (b.y - a.y) as i64;

                if (p.x as i64) < cross_x {
                    inside = !inside;
                }
            }
            j = i;
        }
        inside
    }

    pub fn area(&self) -> i32 {
        let pts = &self.coordinates;
        if pts.len() < 3 {
            return 0;
        }

        let mut twice_area: i128 = 0;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            twice_area += a.x as i128 * b.y as i128 - b.x as i128 * a.y as i128;
        }
        twice_area.abs() as i32 / 2
    }
}
