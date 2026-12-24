use std::io;

use chrono::{Datelike, NaiveDateTime, Timelike};

use crate::record::{DataTypeKind, Record, RecordKind};

pub(crate) struct Encoder<W: io::Write> {
    out: W,
    buf: Vec<u8>,
}

impl<W: io::Write> Encoder<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            buf: Vec::new(),
        }
    }

    pub fn write(&mut self, record: &Record) -> io::Result<()> {
        self.buf.clear();
        encode(record, &mut self.buf).map_err(io::Error::other)?;
        self.out.write_all(&self.buf)
    }
}

pub(crate) fn encode(record: &Record, out: &mut Vec<u8>) -> Result<(), String> {
    let start = out.len();
    let (record_kind, datatype_kind) = kind(record);
    out.extend([0, 0, record_kind as u8, datatype_kind as u8]);
    write_payload(record, out);

    let len = out.len() - start;
    let len =
        u16::try_from(len).map_err(|_| format!("{record_kind:?} record too long ({len} bytes)"))?;
    out[start..start + 2].copy_from_slice(&len.to_be_bytes());
    Ok(())
}

fn kind(record: &Record) -> (RecordKind, DataTypeKind) {
    use DataTypeKind as D;
    use RecordKind as R;

    match record {
        Record::HEADER(_) => (R::HEADER, D::INT2),
        Record::BGNLIB(..) => (R::BGNLIB, D::INT2),
        Record::LIBNAME(_) => (R::LIBNAME, D::ASCIISTRING),
        Record::UNITS(..) => (R::UNITS, D::REAL8),
        Record::ENDLIB => (R::ENDLIB, D::NODATA),
        Record::BGNSTR(..) => (R::BGNSTR, D::INT2),
        Record::STRNAME(_) => (R::STRNAME, D::ASCIISTRING),
        Record::ENDSTR => (R::ENDSTR, D::NODATA),
        Record::BOUNDARY => (R::BOUNDARY, D::NODATA),
        Record::PATH => (R::PATH, D::NODATA),
        Record::SREF => (R::SREF, D::NODATA),
        Record::AREF => (R::AREF, D::NODATA),
        Record::TEXT => (R::TEXT, D::NODATA),
        Record::LAYER(_) => (R::LAYER, D::INT2),
        Record::DATATYPE(_) => (R::DATATYPE, D::INT2),
        Record::WIDTH(_) => (R::WIDTH, D::INT4),
        Record::XY(_) => (R::XY, D::INT4),
        Record::ENDEL => (R::ENDEL, D::NODATA),
        Record::SNAME(_) => (R::SNAME, D::ASCIISTRING),
        Record::COLROW(..) => (R::COLROW, D::INT2),
        Record::TEXTTYPE(_) => (R::TEXTTYPE, D::INT2),
        Record::PRESENTATION(_) => (R::PRESENTATION, D::BITARRAY),
        Record::STRING(_) => (R::STRING, D::ASCIISTRING),
        Record::STRANS(_) => (R::STRANS, D::BITARRAY),
        Record::MAG(_) => (R::MAG, D::REAL8),
        Record::ANGLE(_) => (R::ANGLE, D::REAL8),
        Record::PATHTYPE(_) => (R::PATHTYPE, D::INT2),
        Record::BGNEXTN(_) => (R::BGNEXTN, D::INT4),
        Record::ENDEXTN(_) => (R::ENDEXTN, D::INT4),
        Record::PROPATTR(_) => (R::PROPATTR, D::INT2),
        Record::PROPVALUE(_) => (R::PROPVALUE, D::ASCIISTRING),
    }
}

fn write_payload(record: &Record, out: &mut Vec<u8>) {
    match record {
        Record::HEADER(v)
        | Record::LAYER(v)
        | Record::DATATYPE(v)
        | Record::TEXTTYPE(v)
        | Record::PROPATTR(v) => out.extend(v.to_be_bytes()),
        Record::PRESENTATION(v) | Record::STRANS(v) => out.extend(v.to_be_bytes()),
        Record::WIDTH(v) | Record::BGNEXTN(v) | Record::ENDEXTN(v) => out.extend(v.to_be_bytes()),
        Record::COLROW(columns, rows) => {
            out.extend(columns.to_be_bytes());
            out.extend(rows.to_be_bytes());
        }
        Record::LIBNAME(s)
        | Record::STRNAME(s)
        | Record::SNAME(s)
        | Record::STRING(s)
        | Record::PROPVALUE(s) => write_ascii(out, s),
        Record::UNITS(user_unit, db_unit) => {
            out.extend(encode_real8(*user_unit));
            out.extend(encode_real8(*db_unit));
        }
        Record::MAG(v) | Record::ANGLE(v) => out.extend(encode_real8(*v)),
        Record::BGNLIB(a, b) | Record::BGNSTR(a, b) => {
            write_date(out, a);
            write_date(out, b);
        }
        Record::XY(points) => {
            for p in points {
                out.extend(p.x.to_be_bytes());
                out.extend(p.y.to_be_bytes());
            }
        }
        Record::PATHTYPE(t) => out.extend(i16::from(*t).to_be_bytes()),
        Record::ENDLIB
        | Record::ENDSTR
        | Record::ENDEL
        | Record::BOUNDARY
        | Record::PATH
        | Record::SREF
        | Record::AREF
        | Record::TEXT => {}
    }
}

fn write_ascii(out: &mut Vec<u8>, s: &str) {
    out.extend(s.as_bytes());
    if s.len() % 2 != 0 {
        out.push(0);
    }
}

fn write_date(out: &mut Vec<u8>, date: &NaiveDateTime) {
    for v in [
        date.year(),
        date.month() as i32,
        date.day() as i32,
        date.hour() as i32,
        date.minute() as i32,
        date.second() as i32,
    ] {
        out.extend((v as i16).to_be_bytes());
    }
}

fn encode_real8(value: f64) -> [u8; 8] {
    if value == 0.0 {
        return [0; 8];
    }

    let sign = if value < 0.0 { 0x80 } else { 0 };
    let mut mantissa = value.abs();
    let mut exponent: i32 = 64;
    while mantissa >= 1.0 {
        mantissa /= 16.0;
        exponent += 1;
    }
    while mantissa < 1.0 / 16.0 {
        mantissa *= 16.0;
        exponent -= 1;
    }

    let mut bits = (mantissa * 2f64.powi(56)).round() as u64;
    if bits >= 1 << 56 {
        bits >>= 4;
        exponent += 1;
    }

    let mut bytes = [0u8; 8];
    bytes[0] = sign | (exponent as u8 & 0x7f);
    bytes[1..].copy_from_slice(&bits.to_be_bytes()[1..]);
    bytes
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::{path_type::PathType, point::Point, reader::Reader};

    #[test]
    fn records_round_trip_through_reader() {
        let date = NaiveDate::from_ymd_opt(2024, 5, 17)
            .unwrap()
            .and_hms_opt(13, 45, 9)
            .unwrap();
        let records = vec![
            Record::HEADER(600),
            Record::BGNLIB(date, date),
            Record::LIBNAME("LIB".into()),
            Record::UNITS(0.001, 1e-9),
            Record::BGNSTR(date, date),
            Record::STRNAME("AND2_X1".into()),
            Record::BOUNDARY,
            Record::LAYER(5),
            Record::DATATYPE(0),
            Record::XY(vec![
                Point::new(0, 0),
                Point::new(-10, 0),
                Point::new(-10, 10),
                Point::new(0, 0),
            ]),
            Record::ENDEL,
            Record::PATH,
            Record::PATHTYPE(PathType::Round),
            Record::WIDTH(20),
            Record::XY(vec![Point::new(0, 0), Point::new(5, 5)]),
            Record::ENDEL,
            Record::TEXT,
            Record::TEXTTYPE(1),
            Record::PRESENTATION(0x0005),
            Record::STRANS(0x8000),
            Record::MAG(2.5),
            Record::XY(vec![Point::new(1, 2)]),
            Record::STRING("A".into()),
            Record::ENDEL,
            Record::SREF,
            Record::SNAME("INV".into()),
            Record::XY(vec![Point::new(100, 200)]),
            Record::PROPATTR(1),
            Record::PROPVALUE("x".into()),
            Record::ENDEL,
            Record::ENDSTR,
            Record::ENDLIB,
        ];

        let mut bytes = Vec::new();
        for record in &records {
            encode(record, &mut bytes).unwrap();
        }

        let decoded: Vec<Record> = Reader::new(&bytes).collect::<Result<_, _>>().unwrap();
        assert_eq!(decoded, records);
    }

    #[test]
    fn real8_known_values() {
        assert_eq!(encode_real8(1.0), [0x41, 0x10, 0, 0, 0, 0, 0, 0]);
        assert_eq!(encode_real8(-1.0), [0xC1, 0x10, 0, 0, 0, 0, 0, 0]);
        assert_eq!(encode_real8(0.0), [0; 8]);
    }

    #[test]
    fn header_length_includes_header() {
        let mut bytes = Vec::new();
        encode(&Record::HEADER(600), &mut bytes).unwrap();
        assert_eq!(bytes, [0x00, 0x06, 0x00, 0x02, 0x02, 0x58]);
    }

    #[test]
    fn odd_strings_are_padded() {
        let mut bytes = Vec::new();
        encode(&Record::LIBNAME("ABC".into()), &mut bytes).unwrap();
        assert_eq!(bytes, [0x00, 0x08, 0x02, 0x06, b'A', b'B', b'C', 0]);
    }
}
