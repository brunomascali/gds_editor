use gds::{
    Array, Boundary, Cell, Element, Library, Path, PathType, Point, Property, SRef, Text, Transform,
};

fn property(attribute: i16, value: &str) -> Property {
    Property {
        attribute,
        value: value.into(),
    }
}

fn sample_library() -> Library {
    let square = vec![
        Point::new(0, 0),
        Point::new(100, 0),
        Point::new(100, 100),
        Point::new(0, 100),
        Point::new(0, 0),
    ];
    Library {
        version: 600,
        name: "LIB".into(),
        user_unit: 0.001,
        db_unit: 1e-9,
        cells: vec![
            Cell {
                name: "INV".into(),
                elements: vec![Element::Boundary(Boundary {
                    layer: 1,
                    datatype: 0,
                    coordinates: square,
                    properties: vec![property(1, "shape"), property(2, "")],
                })],
            },
            Cell {
                name: "TOP".into(),
                elements: vec![
                    Element::Path(Path {
                        layer: 9,
                        datatype: 2,
                        path_type: PathType::Round,
                        width: 20,
                        coordinates: vec![Point::new(0, 0), Point::new(50, -50)],
                        properties: vec![property(3, "net")],
                    }),
                    Element::SRef(SRef {
                        cell: "INV".into(),
                        position: Point::new(200, 300),
                        transform: Transform {
                            mirrored: true,
                            angle: 270.,
                            magnification: 1.5,
                        },
                        array: None,
                        properties: vec![property(126, "u1/inv")],
                    }),
                    Element::SRef(SRef {
                        cell: "INV".into(),
                        position: Point::new(-10, 20),
                        transform: Transform::default(),
                        array: Some(Array {
                            columns: 4,
                            rows: 3,
                            column_span: Point::new(400, 0),
                            row_span: Point::new(0, -600),
                        }),
                        properties: vec![],
                    }),
                    Element::Path(Path {
                        layer: 9,
                        datatype: 0,
                        path_type: PathType::Custom { start: 5, end: -3 },
                        width: 20,
                        coordinates: vec![Point::new(0, 0), Point::new(50, 0)],
                        properties: vec![],
                    }),
                    Element::Text(Text {
                        layer: 11,
                        text: "OUT".into(),
                        position: Point::new(10, 20),
                        text_type: 0,
                        presentation: 0b0101,
                        transform: Transform {
                            magnification: 2.,
                            angle: 90.,
                            mirrored: false,
                        },
                        properties: vec![property(4, "label")],
                    }),
                ],
            },
        ],
    }
}

#[test]
fn write_then_parse_gives_the_same_library() {
    let library = sample_library();

    let mut bytes = Vec::new();
    gds::write(&library, &mut bytes).unwrap();

    assert_eq!(gds::parse(&bytes).unwrap(), library);
}

#[test]
fn open_boundaries_are_closed_on_write() {
    let mut library = sample_library();
    let Element::Boundary(boundary) = &mut library.cells[0].elements[0] else {
        unreachable!()
    };
    boundary.coordinates.pop();

    let mut bytes = Vec::new();
    gds::write(&library, &mut bytes).unwrap();

    assert_eq!(gds::parse(&bytes).unwrap(), sample_library());
}
