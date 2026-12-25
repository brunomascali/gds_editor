use crate::{
    drc::{EdgeRelation, width},
    edge::{Edge, Orientation},
    path_type::PathType,
    point::Point,
    transform::Transform,
};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Property {
    pub attribute: i16,
    pub value: String,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Boundary {
    pub layer: i16,
    pub datatype: i16,
    pub coordinates: Vec<Point>,
    pub properties: Vec<Property>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SRef {
    pub cell: String,
    pub position: Point,
    pub transform: Transform,
    pub array: Option<Array>,
    pub properties: Vec<Property>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Array {
    pub columns: i16,
    pub rows: i16,
    pub column_span: Point,
    pub row_span: Point,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Path {
    pub layer: i16,
    pub datatype: i16,
    pub path_type: PathType,
    pub width: i32,
    pub coordinates: Vec<Point>,
    pub properties: Vec<Property>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Text {
    pub layer: i16,
    pub text: String,
    pub position: Point,
    pub text_type: i16,
    pub presentation: u16,
    pub transform: Transform,
    pub properties: Vec<Property>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    Boundary(Boundary),
    Path(Path),
    SRef(SRef),
    Text(Text),
}

impl Element {
    pub fn properties(&self) -> &[Property] {
        match self {
            Element::Boundary(boundary) => &boundary.properties,
            Element::Path(path) => &path.properties,
            Element::SRef(sref) => &sref.properties,
            Element::Text(text) => &text.properties,
        }
    }

    pub(crate) fn properties_mut(&mut self) -> &mut Vec<Property> {
        match self {
            Element::Boundary(boundary) => &mut boundary.properties,
            Element::Path(path) => &mut path.properties,
            Element::SRef(sref) => &mut sref.properties,
            Element::Text(text) => &mut text.properties,
        }
    }
}

impl Boundary {
    pub fn rectangle(layer: i16, corner: Point, opposite: Point) -> Option<Self> {
        let (left, right) = (corner.x.min(opposite.x), corner.x.max(opposite.x));
        let (bottom, top) = (corner.y.min(opposite.y), corner.y.max(opposite.y));
        if left == right || bottom == top {
            return None;
        }
        Some(Self {
            layer,
            coordinates: vec![
                Point::new(left, bottom),
                Point::new(right, bottom),
                Point::new(right, top),
                Point::new(left, top),
                Point::new(left, bottom),
            ],
            ..Default::default()
        })
    }

    pub fn is_rectangle(&self) -> bool {
        let edges = self.edges();
        edges.len() == 4 && edges.iter().all(|edge| edge.orientation().is_some())
    }

    pub fn resized(&self, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || !self.is_rectangle() {
            return None;
        }
        let min = self.lower_left()?;
        let (right, top) = (min.x.checked_add(width)?, min.y.checked_add(height)?);
        let coordinates = self
            .coordinates
            .iter()
            .map(|p| {
                Point::new(
                    if p.x == min.x { min.x } else { right },
                    if p.y == min.y { min.y } else { top },
                )
            })
            .collect();
        Some(Self {
            coordinates,
            ..self.clone()
        })
    }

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

    pub(crate) fn encloses(&self, other: &Boundary) -> bool {
        let points = || self.coordinates.iter().chain(&other.coordinates);
        let mut xs: Vec<i32> = points().map(|p| p.x).collect();
        let mut ys: Vec<i32> = points().map(|p| p.y).collect();
        xs.sort_unstable();
        xs.dedup();
        ys.sort_unstable();
        ys.dedup();

        xs.iter().all(|&x| {
            ys.iter().all(|&y| {
                let cell = Point::new(x, y);
                !other.contains(cell) || self.contains(cell)
            })
        })
    }

    pub fn area(&self) -> i64 {
        (twice_signed_area(&self.coordinates).abs() / 2) as i64
    }

    pub fn edges(&self) -> Vec<Edge> {
        let mut vertices = self.coordinates.clone();
        vertices.dedup();
        while vertices.len() > 1 && vertices.first() == vertices.last() {
            vertices.pop();
        }

        let count = vertices.len();
        let mut corners: Vec<Point> = (0..count)
            .filter(|&i| {
                let previous = vertices[(i + count - 1) % count];
                let next = vertices[(i + 1) % count];
                !continues_straight(previous, vertices[i], next)
            })
            .map(|i| vertices[i])
            .collect();
        if corners.len() < 3 {
            return Vec::new();
        }
        if twice_signed_area(&corners) < 0 {
            corners.reverse();
        }

        (0..corners.len())
            .map(|i| {
                let end = corners[(i + 1) % corners.len()];
                Edge::from_vertices(corners[i], end, self.layer)
            })
            .collect()
    }

    pub fn widths(&self) -> Option<Vec<EdgeRelation>> {
        let edges = self.edges();
        if edges.iter().any(|edge| edge.orientation().is_none()) {
            return None;
        }

        let mut widths = width::widths(&edges, Orientation::Vertical);
        widths.extend(width::widths(&edges, Orientation::Horizontal));
        Some(widths)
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

fn twice_signed_area(points: &[Point]) -> i128 {
    (0..points.len())
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            a.x as i128 * b.y as i128 - b.x as i128 * a.y as i128
        })
        .sum()
}

fn continues_straight(previous: Point, vertex: Point, next: Point) -> bool {
    let (ax, ay) = (
        vertex.x as i128 - previous.x as i128,
        vertex.y as i128 - previous.y as i128,
    );
    let (bx, by) = (
        next.x as i128 - vertex.x as i128,
        next.y as i128 - vertex.y as i128,
    );
    ax * by == ay * bx && ax * bx + ay * by > 0
}

impl From<Boundary> for Element {
    fn from(boundary: Boundary) -> Self {
        Self::Boundary(boundary)
    }
}

impl From<Text> for Element {
    fn from(text: Text) -> Self {
        Self::Text(text)
    }
}

impl Element {
    pub fn layer(&self) -> Option<i16> {
        match self {
            Element::Boundary(boundary) => Some(boundary.layer),
            Element::Path(path) => Some(path.layer),
            Element::Text(text) => Some(text.layer),
            Element::SRef(_) => None,
        }
    }

    pub(crate) fn on_layer(mut self, new: i16) -> Self {
        match &mut self {
            Element::Boundary(Boundary { layer, .. })
            | Element::Path(Path { layer, .. })
            | Element::Text(Text { layer, .. }) => *layer = new,
            Element::SRef(_) => {}
        }
        self
    }

    pub fn points(&self) -> &[Point] {
        match self {
            Element::Boundary(boundary) => &boundary.coordinates,
            Element::Path(path) => &path.coordinates,
            Element::SRef(sref) => std::slice::from_ref(&sref.position),
            Element::Text(text) => std::slice::from_ref(&text.position),
        }
    }

    pub(crate) fn points_mut(&mut self) -> &mut [Point] {
        match self {
            Element::Boundary(boundary) => &mut boundary.coordinates,
            Element::Path(path) => &mut path.coordinates,
            Element::SRef(sref) => std::slice::from_mut(&mut sref.position),
            Element::Text(text) => std::slice::from_mut(&mut text.position),
        }
    }

    pub fn translate(&mut self, offset: Point) {
        match self {
            Element::Boundary(boundary) => boundary.translate(offset),
            Element::Path(path) => path.translate(offset),
            Element::SRef(sref) => sref.translate(offset),
            Element::Text(text) => text.translate(offset),
        }
    }

    pub fn scale(&mut self, factor: f64) {
        let scaled = |length: i32| (f64::from(length) * factor).round() as i32;
        let scaled_point = |p: Point| Point::new(scaled(p.x), scaled(p.y));
        for p in self.points_mut() {
            *p = scaled_point(*p);
        }
        match self {
            Element::Path(path) => path.width = scaled(path.width),
            Element::SRef(SRef {
                array: Some(array), ..
            }) => {
                array.column_span = scaled_point(array.column_span);
                array.row_span = scaled_point(array.row_span);
            }
            _ => {}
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
    pub fn positions(&self) -> Vec<Point> {
        let Some(array) = self.array else {
            return vec![self.position];
        };
        let share = |span: i32, index: i16, count: i16| {
            (i64::from(span) * i64::from(index) / i64::from(count)) as i32
        };
        let step = |span: Point, index, count| {
            Point::new(share(span.x, index, count), share(span.y, index, count))
        };
        (0..array.rows)
            .flat_map(|row| (0..array.columns).map(move |column| (row, column)))
            .map(|(row, column)| {
                self.position
                    + step(array.column_span, column, array.columns)
                    + step(array.row_span, row, array.rows)
            })
            .collect()
    }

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
    fn rectangle_is_the_same_from_any_pair_of_opposite_corners() {
        let expected = Boundary {
            layer: 11,
            ..boundary(&[(0, 5), (20, 5), (20, 10), (0, 10), (0, 5)])
        };
        for (corner, opposite) in [
            ((0, 5), (20, 10)),
            ((20, 10), (0, 5)),
            ((0, 10), (20, 5)),
            ((20, 5), (0, 10)),
        ] {
            let point = |(x, y)| Point::new(x, y);
            let rectangle = Boundary::rectangle(11, point(corner), point(opposite));
            assert_eq!(rectangle, Some(expected.clone()));
        }
    }

    #[test]
    fn rectangle_needs_both_width_and_height() {
        let origin = Point::new(0, 0);
        assert_eq!(Boundary::rectangle(11, origin, origin), None);
        assert_eq!(Boundary::rectangle(11, origin, Point::new(10, 0)), None);
        assert_eq!(Boundary::rectangle(11, origin, Point::new(0, 10)), None);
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

    fn assert_edges(points: &[(i32, i32)], expected: &[((i32, i32), (i32, i32))]) {
        let shape = Boundary {
            layer: 11,
            ..boundary(points)
        };
        let edges = shape.edges();
        assert_eq!(edges.len(), expected.len(), "{edges:?}");
        for &((x0, y0), (x1, y1)) in expected {
            let edge = Edge::from_vertices(Point::new(x0, y0), Point::new(x1, y1), 11);
            assert!(edges.contains(&edge), "missing {edge:?} in {edges:?}");
        }
    }

    #[test]
    fn edges_are_counterclockwise_for_any_input_order() {
        let expected = [
            ((0, 0), (10, 0)),
            ((10, 0), (10, 5)),
            ((10, 5), (0, 5)),
            ((0, 5), (0, 0)),
        ];
        assert_edges(&[(0, 0), (10, 0), (10, 5), (0, 5)], &expected);
        assert_edges(&[(0, 0), (10, 0), (10, 5), (0, 5), (0, 0)], &expected);
        assert_edges(&[(0, 0), (0, 5), (10, 5), (10, 0)], &expected);
        assert_edges(&[(0, 0), (0, 5), (10, 5), (10, 0), (0, 0)], &expected);
    }

    #[test]
    fn edges_merge_repeated_and_collinear_vertices() {
        assert_edges(
            &[
                (5, 0),
                (8, 0),
                (10, 0),
                (10, 0),
                (10, 5),
                (0, 5),
                (0, 0),
                (5, 0),
            ],
            &[
                ((0, 0), (10, 0)),
                ((10, 0), (10, 5)),
                ((10, 5), (0, 5)),
                ((0, 5), (0, 0)),
            ],
        );
    }

    #[test]
    fn degenerate_boundaries_have_no_edges() {
        assert_edges(&[], &[]);
        assert_edges(&[(1, 1), (1, 1)], &[]);
        assert_edges(&[(0, 0), (10, 0), (0, 0)], &[]);
    }

    fn measured(points: &[(i32, i32)]) -> Vec<(Orientation, i32, i32, i32)> {
        let mut found: Vec<_> = boundary(points)
            .widths()
            .unwrap()
            .iter()
            .map(|width| {
                let (a, b) = (width.first.start, width.first.end);
                match width.first.orientation().unwrap() {
                    Orientation::Vertical => (
                        Orientation::Vertical,
                        width.distance,
                        a.y.min(b.y),
                        a.y.max(b.y),
                    ),
                    Orientation::Horizontal => (
                        Orientation::Horizontal,
                        width.distance,
                        a.x.min(b.x),
                        a.x.max(b.x),
                    ),
                }
            })
            .collect();
        found.sort_by_key(|&(orientation, distance, low, high)| {
            (orientation == Orientation::Horizontal, low, high, distance)
        });
        found
    }

    #[test]
    fn encloses_needs_the_whole_polygon_inside() {
        let u = boundary(&[
            (0, 0),
            (30, 0),
            (30, 20),
            (20, 20),
            (20, 5),
            (10, 5),
            (10, 20),
            (0, 20),
        ]);
        let rect = |x0, y0, x1, y1| boundary(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);

        assert!(u.encloses(&rect(0, 0, 10, 20)));
        assert!(u.encloses(&u));
        assert!(!u.encloses(&rect(0, 10, 30, 15)));
        assert!(!u.encloses(&rect(12, 7, 18, 15)));
        assert!(!rect(2, 2, 8, 8).encloses(&u));
    }

    #[test]
    fn widths_of_a_rectangle() {
        use Orientation::{Horizontal, Vertical};
        assert_eq!(
            measured(&[(0, 0), (10, 0), (10, 5), (0, 5)]),
            [(Vertical, 10, 0, 5), (Horizontal, 5, 0, 10)]
        );
    }

    #[test]
    fn widths_of_an_l_shape() {
        use Orientation::{Horizontal, Vertical};
        assert_eq!(
            measured(&[(0, 0), (40, 0), (40, 10), (10, 10), (10, 50), (0, 50)]),
            [
                (Vertical, 40, 0, 10),
                (Vertical, 10, 10, 50),
                (Horizontal, 50, 0, 10),
                (Horizontal, 10, 10, 40),
            ]
        );
    }

    #[test]
    fn widths_skip_the_gap_of_a_u_shape() {
        use Orientation::{Horizontal, Vertical};
        assert_eq!(
            measured(&[
                (0, 0),
                (30, 0),
                (30, 20),
                (22, 20),
                (22, 5),
                (10, 5),
                (10, 20),
                (0, 20),
            ]),
            [
                (Vertical, 30, 0, 5),
                (Vertical, 8, 5, 20),
                (Vertical, 10, 5, 20),
                (Horizontal, 20, 0, 10),
                (Horizontal, 5, 10, 22),
                (Horizontal, 20, 22, 30),
            ]
        );
    }

    #[test]
    fn widths_ignore_the_cut_leading_to_a_hole() {
        let widths = measured(&[
            (0, 0),
            (30, 0),
            (30, 30),
            (0, 30),
            (0, 15),
            (10, 15),
            (10, 20),
            (20, 20),
            (20, 10),
            (10, 10),
            (10, 15),
            (0, 15),
        ]);
        let distances: Vec<_> = widths.iter().map(|&(_, distance, ..)| distance).collect();
        assert!(distances.iter().all(|&d| d == 10 || d == 30), "{widths:?}");
        assert!(widths.contains(&(Orientation::Horizontal, 30, 0, 10)));
    }

    #[test]
    fn widths_are_unsupported_for_diagonal_edges() {
        assert_eq!(boundary(&[(0, 0), (10, 0), (0, 10)]).widths(), None);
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
    fn scale_changes_every_length() {
        let mut path = Element::Path(Path {
            width: 50,
            coordinates: vec![Point::new(-20, 0), Point::new(125, 40)],
            ..Default::default()
        });
        let mut array = Element::SRef(SRef {
            position: Point::new(30, 10),
            array: Some(Array {
                columns: 2,
                rows: 1,
                column_span: Point::new(200, 0),
                row_span: Point::new(0, 100),
            }),
            ..Default::default()
        });
        path.scale(0.1);
        array.scale(10.);
        assert!(matches!(path, Element::Path(Path { width: 5, .. })));
        assert_eq!(path.points(), [Point::new(-2, 0), Point::new(13, 4)]);
        assert_eq!(array.points(), [Point::new(300, 100)]);
        let Element::SRef(SRef {
            array: Some(array), ..
        }) = array
        else {
            unreachable!()
        };
        assert_eq!((array.columns, array.rows), (2, 1));
        assert_eq!(array.column_span, Point::new(2000, 0));
        assert_eq!(array.row_span, Point::new(0, 1000));
    }

    #[test]
    fn translate_sref_and_text_move_position() {
        let mut sref = Element::SRef(SRef {
            cell: "SUB".into(),
            position: Point::new(5, 5),
            ..Default::default()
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
