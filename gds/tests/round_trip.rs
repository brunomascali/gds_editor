use gds::{Boundary, Cell, Element, Library, Path, PathType, Point, SRef, Text};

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
                    }),
                    Element::SRef(SRef {
                        cell: "INV".into(),
                        position: Point::new(200, 300),
                    }),
                    Element::Text(Text {
                        layer: 11,
                        text: "OUT".into(),
                        position: Point::new(10, 20),
                        text_type: 0,
                        presentation: 0b0101,
                        magnification: 2.0,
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
