use chrono::{Local, NaiveDateTime};

use crate::{Cell, Element, Library, PathType, Transform, builder::MIRRORED, record::Record};

pub(crate) fn records(library: &Library) -> Vec<Record> {
    let now = Local::now().naive_local();
    let mut out = vec![
        Record::HEADER(library.version),
        Record::BGNLIB(now, now),
        Record::LIBNAME(library.name.clone()),
        Record::UNITS(library.user_unit, library.db_unit),
    ];
    for cell in &library.cells {
        cell_records(cell, now, &mut out);
    }
    out.push(Record::ENDLIB);
    out
}

fn cell_records(cell: &Cell, now: NaiveDateTime, out: &mut Vec<Record>) {
    out.push(Record::BGNSTR(now, now));
    out.push(Record::STRNAME(cell.name.clone()));
    for element in &cell.elements {
        element_records(element, out);
        for property in element.properties() {
            out.push(Record::PROPATTR(property.attribute));
            out.push(Record::PROPVALUE(property.value.clone()));
        }
        out.push(Record::ENDEL);
    }
    out.push(Record::ENDSTR);
}

fn element_records(element: &Element, out: &mut Vec<Record>) {
    match element {
        Element::Boundary(b) => {
            let mut coordinates = b.coordinates.clone();
            if let (Some(&first), Some(&last)) = (coordinates.first(), coordinates.last())
                && first != last
            {
                coordinates.push(first);
            }
            out.push(Record::BOUNDARY);
            out.push(Record::LAYER(b.layer));
            out.push(Record::DATATYPE(b.datatype));
            out.push(Record::XY(coordinates));
        }
        Element::Path(p) => {
            out.push(Record::PATH);
            out.push(Record::LAYER(p.layer));
            out.push(Record::DATATYPE(p.datatype));
            out.push(Record::PATHTYPE(p.path_type));
            out.push(Record::WIDTH(p.width));
            if let PathType::Custom { start, end } = p.path_type {
                out.push(Record::BGNEXTN(start));
                out.push(Record::ENDEXTN(end));
            }
            out.push(Record::XY(p.coordinates.clone()));
        }
        Element::SRef(s) => {
            out.push(if s.array.is_some() {
                Record::AREF
            } else {
                Record::SREF
            });
            out.push(Record::SNAME(s.cell.clone()));
            transform_records(&s.transform, out);
            let mut points = vec![s.position];
            if let Some(array) = s.array {
                out.push(Record::COLROW(array.columns, array.rows));
                points.push(s.position + array.column_span);
                points.push(s.position + array.row_span);
            }
            out.push(Record::XY(points));
        }
        Element::Text(t) => {
            out.push(Record::TEXT);
            out.push(Record::LAYER(t.layer));
            out.push(Record::TEXTTYPE(t.text_type));
            if t.presentation != 0 {
                out.push(Record::PRESENTATION(t.presentation));
            }
            transform_records(&t.transform, out);
            out.push(Record::XY(vec![t.position]));
            out.push(Record::STRING(t.text.clone()));
        }
    }
}

fn transform_records(transform: &Transform, out: &mut Vec<Record>) {
    if *transform == Transform::default() {
        return;
    }
    out.push(Record::STRANS(if transform.mirrored {
        MIRRORED
    } else {
        0
    }));
    if transform.magnification != 1. {
        out.push(Record::MAG(transform.magnification));
    }
    if transform.angle != 0. {
        out.push(Record::ANGLE(transform.angle));
    }
}
