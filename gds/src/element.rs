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
    pub layer: i16,
    pub text: String,
    pub position: Point,
    pub text_type: i16,
    pub presentation: u16,
    pub magnification: f64,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            layer: 0,
            text: String::new(),
            position: Point::default(),
            text_type: 0,
            presentation: 0,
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

    pub fn area(&self) -> i64 {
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
        (twice_area.abs() / 2) as i64
    }

    pub fn perimeter(&self) -> f64 {
        let pts = &self.coordinates;
        (0..pts.len())
            .map(|i| {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                (b.x as f64 - a.x as f64).hypot(b.y as f64 - a.y as f64)
            })
            .sum()
    }

    pub fn lower_left(&self) -> Option<Point> {
        let x = self.coordinates.iter().map(|p| p.x).min()?;
        let y = self.coordinates.iter().map(|p| p.y).min()?;
        Some(Point::new(x, y))
    }

    pub fn translate(&mut self, offset: Point) {
        for p in &mut self.coordinates {
            *p = *p + offset;
        }
    }
}

impl Element {
    pub fn translate(&mut self, offset: Point) {
        match self {
            Element::Boundary(boundary) => boundary.translate(offset),
            Element::Path(path) => path.translate(offset),
            Element::SRef(sref) => sref.translate(offset),
            Element::Text(text) => text.translate(offset),
        }
    }
}

impl Path {
    pub fn translate(&mut self, offset: Point) {
        for p in &mut self.coordinates {
            *p = *p + offset;
        }
    }
}

impl SRef {
    pub fn translate(&mut self, offset: Point) {
        self.position = self.position + offset;
    }
}

impl Text {
    pub fn anchor(&self) -> (f32, f32) {
        let fraction = |bits: u16| match bits & 0b11 {
            0 => 0.,
            1 => 0.5,
            _ => 1.,
        };
        (
            fraction(self.presentation),
            fraction(self.presentation >> 2),
        )
    }

    pub fn translate(&mut self, offset: Point) {
        self.position = self.position + offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boundary(points: &[(i32, i32)]) -> Boundary {
        Boundary {
            coordinates: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn text_anchor_follows_presentation() {
        let anchor = |presentation| {
            Text {
                presentation,
                ..Default::default()
            }
            .anchor()
        };
        assert_eq!(anchor(0b0000), (0., 0.));
        assert_eq!(anchor(0b0101), (0.5, 0.5));
        assert_eq!(anchor(0b0100), (0., 0.5));
        assert_eq!(anchor(0b1010), (1., 1.));
    }

    #[test]
    fn measurements_of_an_l_shape() {
        let open = boundary(&[(5, -2), (15, -2), (15, 3), (10, 3), (10, 8), (5, 8)]);
        let mut closed = open.clone();
        closed.coordinates.push(Point::new(5, -2));
        for shape in [open, closed] {
            assert_eq!(shape.area(), 75);
            assert_eq!(shape.perimeter(), 40.);
            assert_eq!(shape.lower_left(), Some(Point::new(5, -2)));
        }
    }

    #[test]
    fn area_does_not_overflow_for_large_shapes() {
        let shape = boundary(&[(0, 0), (100_000, 0), (100_000, 100_000), (0, 100_000)]);
        assert_eq!(shape.area(), 10_000_000_000);
    }

    #[test]
    fn translate_boundary_moves_every_coordinate() {
        let mut element = Element::Boundary(Boundary {
            coordinates: vec![Point::new(0, 0), Point::new(10, 0), Point::new(10, 5)],
            ..Default::default()
        });
        element.translate(Point::new(3, -2));
        let Element::Boundary(boundary) = element else {
            unreachable!()
        };
        assert_eq!(
            boundary.coordinates,
            vec![Point::new(3, -2), Point::new(13, -2), Point::new(13, 3)]
        );
    }

    #[test]
    fn translate_path_moves_every_coordinate() {
        let mut element = Element::Path(Path {
            coordinates: vec![Point::new(1, 1), Point::new(4, 1)],
            ..Default::default()
        });
        element.translate(Point::new(-1, 2));
        let Element::Path(path) = element else {
            unreachable!()
        };
        assert_eq!(path.coordinates, vec![Point::new(0, 3), Point::new(3, 3)]);
    }

    #[test]
    fn translate_sref_and_text_move_position() {
        let mut sref = Element::SRef(SRef {
            cell: "SUB".into(),
            position: Point::new(5, 5),
        });
        let mut text = Element::Text(Text {
            position: Point::new(-5, 0),
            ..Default::default()
        });
        sref.translate(Point::new(1, 1));
        text.translate(Point::new(1, 1));
        assert!(
            matches!(sref, Element::SRef(SRef { position, .. }) if position == Point::new(6, 6))
        );
        assert!(
            matches!(text, Element::Text(Text { position, .. }) if position == Point::new(-4, 1))
        );
    }
}
