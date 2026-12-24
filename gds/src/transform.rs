use crate::Point;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub mirrored: bool,
    pub angle: f64,
    pub magnification: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            mirrored: false,
            angle: 0.,
            magnification: 1.,
        }
    }
}

impl Transform {
    pub fn apply(&self, p: Point) -> Point {
        let (x, y) = (f64::from(p.x), f64::from(p.y));
        let y = if self.mirrored { -y } else { y };
        let (sin, cos) = self.direction();
        let scaled = |value: f64| (value * self.magnification).round() as i32;
        Point::new(scaled(x * cos - y * sin), scaled(x * sin + y * cos))
    }

    fn direction(&self) -> (f64, f64) {
        match self.angle.rem_euclid(360.) {
            0. => (0., 1.),
            90. => (1., 0.),
            180. => (0., -1.),
            270. => (-1., 0.),
            angle => angle.to_radians().sin_cos(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirroring_comes_before_rotation() {
        let apply = |mirrored, angle, magnification| {
            let transform = Transform {
                mirrored,
                angle,
                magnification,
            };
            let p = transform.apply(Point::new(10, 3));
            (p.x, p.y)
        };
        assert_eq!(apply(false, 0., 1.), (10, 3));
        assert_eq!(apply(false, 90., 1.), (-3, 10));
        assert_eq!(apply(false, 180., 1.), (-10, -3));
        assert_eq!(apply(false, -90., 1.), (3, -10));
        assert_eq!(apply(true, 0., 1.), (10, -3));
        assert_eq!(apply(true, 90., 1.), (3, 10));
        assert_eq!(apply(true, 180., 1.), (-10, 3));
        assert_eq!(apply(false, 0., 2.5), (25, 8));
        assert_eq!(apply(false, 45., 1.), (5, 9));
    }

    #[test]
    fn right_angles_are_exact_far_from_the_origin() {
        let transform = Transform {
            angle: 270.,
            ..Default::default()
        };
        let p = transform.apply(Point::new(2_000_000_001, -1_999_999_999));
        assert_eq!(p, Point::new(-1_999_999_999, -2_000_000_001));
    }
}
