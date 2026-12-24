use crate::{
    cell::Cell,
    element::{self, Array, Element, Property},
    library::Library,
    path_type::PathType,
    record::Record,
    transform::Transform,
};

pub(crate) const MIRRORED: u16 = 0x8000;

pub(crate) fn build(
    records: impl IntoIterator<Item = Result<Record, String>>,
) -> Result<Library, String> {
    let mut builder = Builder::default();
    for record in records {
        builder.push(record?)?;
    }
    builder.library.ok_or_else(|| "Missing BGNLIB".into())
}

#[derive(Default)]
struct Builder {
    version: i16,
    library: Option<Library>,
    cell: Option<Cell>,
    element: Option<Element>,
}

impl Builder {
    fn push(&mut self, record: Record) -> Result<(), String> {
        match record {
            Record::HEADER(version) => self.version = version,
            Record::BGNLIB(_last_modified, _last_access) => {
                self.library = Some(Library {
                    version: self.version,
                    ..Default::default()
                });
            }
            Record::LIBNAME(name) => {
                self.library.as_mut().ok_or("LIBNAME before BGNLIB")?.name = name;
            }
            Record::UNITS(user_unit, db_unit) => {
                let library = self.library.as_mut().ok_or("UNITS before BGNLIB")?;
                library.user_unit = user_unit;
                library.db_unit = db_unit;
            }
            Record::ENDLIB => {
                self.library.as_ref().ok_or("No library to end")?;
            }
            Record::BGNSTR(_creation, _last_modification) => {
                self.cell = Some(Cell::default());
            }
            Record::STRNAME(name) => {
                if let Some(cell) = self.cell.as_mut() {
                    cell.name = name;
                }
            }
            Record::ENDSTR => {
                let cell = self.cell.take().ok_or("Missing cell start")?;
                self.library
                    .as_mut()
                    .ok_or("No library to add cell")?
                    .cells
                    .push(cell);
            }
            Record::BOUNDARY => {
                self.element = Some(Element::Boundary(element::Boundary::default()));
            }
            Record::PATH => {
                self.element = Some(Element::Path(element::Path::default()));
            }
            Record::SREF => {
                self.element = Some(Element::SRef(element::SRef::default()));
            }
            Record::AREF => {
                self.element = Some(Element::SRef(element::SRef {
                    array: Some(Array::default()),
                    ..Default::default()
                }));
            }
            Record::TEXT => {
                self.element = Some(Element::Text(element::Text::default()));
            }
            Record::ENDEL => {
                let element = self.element.take().ok_or("Missing element start")?;
                self.cell
                    .as_mut()
                    .ok_or("No cell to add element")?
                    .elements
                    .push(element);
            }
            Record::LAYER(value) => match self.element.as_mut() {
                Some(Element::Boundary(element::Boundary { layer, .. }))
                | Some(Element::Path(element::Path { layer, .. }))
                | Some(Element::Text(element::Text { layer, .. })) => *layer = value,
                _ => {}
            },
            Record::DATATYPE(value) => match self.element.as_mut() {
                Some(Element::Boundary(element::Boundary { datatype, .. }))
                | Some(Element::Path(element::Path { datatype, .. })) => *datatype = value,
                _ => {}
            },
            Record::XY(points) => match self.element.as_mut() {
                Some(Element::Boundary(element::Boundary { coordinates, .. }))
                | Some(Element::Path(element::Path { coordinates, .. })) => {
                    coordinates.extend(points);
                }
                Some(Element::SRef(sref)) => match (&mut sref.array, points.as_slice()) {
                    (None, &[position]) => sref.position = position,
                    (Some(array), &[position, column_end, row_end]) => {
                        sref.position = position;
                        array.column_span = column_end - position;
                        array.row_span = row_end - position;
                    }
                    _ => return Err(format!("Wrong number of points to place {}", sref.cell)),
                },
                Some(Element::Text(element::Text { position, .. })) => {
                    if let Some(&last) = points.last() {
                        *position = last;
                    }
                }
                None => return Err("XY outside an element".into()),
            },
            Record::COLROW(columns, rows) => {
                if let Some(array) = self.sref().and_then(|sref| sref.array.as_mut()) {
                    (array.columns, array.rows) = (columns, rows);
                }
            }
            Record::SNAME(name) => {
                if let Some(sref) = self.sref() {
                    sref.cell = name;
                }
            }
            Record::PATHTYPE(value) => {
                if let Some(Element::Path(element::Path { path_type, .. })) = self.element.as_mut()
                {
                    *path_type = value;
                }
            }
            Record::WIDTH(value) => {
                if let Some(Element::Path(element::Path { width, .. })) = self.element.as_mut() {
                    *width = value;
                }
            }
            Record::STRING(value) => {
                if let Some(Element::Text(element::Text { text, .. })) = self.element.as_mut() {
                    *text = value;
                }
            }
            Record::TEXTTYPE(value) => {
                if let Some(Element::Text(element::Text { text_type, .. })) = self.element.as_mut()
                {
                    *text_type = value;
                }
            }
            Record::BGNEXTN(value) => {
                if let Some(PathType::Custom { start, .. }) = self.path_type() {
                    *start = value;
                }
            }
            Record::ENDEXTN(value) => {
                if let Some(PathType::Custom { end, .. }) = self.path_type() {
                    *end = value;
                }
            }
            Record::STRANS(flags) => {
                if let Some(transform) = self.transform() {
                    transform.mirrored = flags & MIRRORED != 0;
                }
            }
            Record::MAG(value) => {
                if let Some(transform) = self.transform() {
                    transform.magnification = value;
                }
            }
            Record::ANGLE(value) => {
                if let Some(transform) = self.transform() {
                    transform.angle = value;
                }
            }
            Record::PRESENTATION(value) => {
                if let Some(Element::Text(element::Text { presentation, .. })) =
                    self.element.as_mut()
                {
                    *presentation = value;
                }
            }
            Record::PROPATTR(attribute) => {
                if let Some(element) = self.element.as_mut() {
                    element.properties_mut().push(Property {
                        attribute,
                        value: String::new(),
                    });
                }
            }
            Record::PROPVALUE(value) => {
                let element = self.element.as_mut();
                if let Some(property) = element.and_then(|e| e.properties_mut().last_mut()) {
                    property.value = value;
                }
            }
        }
        Ok(())
    }

    fn sref(&mut self) -> Option<&mut element::SRef> {
        match self.element.as_mut()? {
            Element::SRef(sref) => Some(sref),
            _ => None,
        }
    }

    fn path_type(&mut self) -> Option<&mut PathType> {
        match self.element.as_mut()? {
            Element::Path(path) => Some(&mut path.path_type),
            _ => None,
        }
    }

    fn transform(&mut self) -> Option<&mut Transform> {
        match self.element.as_mut()? {
            Element::SRef(sref) => Some(&mut sref.transform),
            Element::Text(text) => Some(&mut text.transform),
            _ => None,
        }
    }
}
