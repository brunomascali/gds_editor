use chrono::{NaiveDate, NaiveDateTime};

use crate::{
    path_type::PathType,
    point::Point,
    record::{DataTypeKind, Record, RecordKind},
};

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    done: bool,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            done: false,
        }
    }

    fn next_record(&mut self) -> Result<Option<Record>, String> {
        let Some(header) = self.data.get(self.pos..self.pos + 4) else {
            return Ok(None);
        };
        let total = u16::from_be_bytes([header[0], header[1]]) as usize;
        if total < 4 {
            return Ok(None);
        }
        let record_kind = RecordKind::try_from(header[2])?;
        let datatype_kind = DataTypeKind::try_from(header[3])?;
        let payload = self
            .data
            .get(self.pos + 4..self.pos + total)
            .ok_or_else(|| format!("{record_kind:?} record runs past the end of the file"))?;
        self.pos += total;

        decode(record_kind, datatype_kind, payload).map(Some)
    }
}

impl Iterator for Reader<'_> {
    type Item = Result<Record, String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let item = self.next_record().transpose();
        if matches!(item, None | Some(Err(_)) | Some(Ok(Record::ENDLIB))) {
            self.done = true;
        }
        item
    }
}

fn decode(kind: RecordKind, datatype: DataTypeKind, p: &[u8]) -> Result<Record, String> {
    use DataTypeKind as D;
    use RecordKind as R;

    let record = match (kind, datatype) {
        (R::HEADER, D::INT2) => Record::HEADER(int2(p)?),
        (R::BGNLIB, D::INT2) => {
            let (last_modified, last_access) = two_dates(p)?;
            Record::BGNLIB(last_modified, last_access)
        }
        (R::LIBNAME, D::ASCIISTRING) => Record::LIBNAME(ascii(p)),
        (R::UNITS, D::REAL8) => {
            if p.len() != 16 {
                return Err("UNITS should have length 16".into());
            }
            Record::UNITS(real8(&p[..8])?, real8(&p[8..])?)
        }
        (R::ENDLIB, D::NODATA) => Record::ENDLIB,
        (R::BGNSTR, D::INT2) => {
            let (creation, last_modification) = two_dates(p)?;
            Record::BGNSTR(creation, last_modification)
        }
        (R::STRNAME, D::ASCIISTRING) => Record::STRNAME(ascii(p)),
        (R::ENDSTR, D::NODATA) => Record::ENDSTR,
        (R::BOUNDARY, D::NODATA) => Record::BOUNDARY,
        (R::PATH, D::NODATA) => Record::PATH,
        (R::SREF, D::NODATA) => Record::SREF,
        (R::AREF, D::NODATA) => Record::AREF,
        (R::TEXT, D::NODATA) => Record::TEXT,
        (R::LAYER, D::INT2) => Record::LAYER(int2(p)?),
        (R::DATATYPE, D::INT2) => Record::DATATYPE(int2(p)?),
        (R::WIDTH, D::INT4) => Record::WIDTH(int4(p)?),
        (R::XY, D::INT4) => Record::XY(points(p)?),
        (R::ENDEL, D::NODATA) => Record::ENDEL,
        (R::SNAME, D::ASCIISTRING) => Record::SNAME(ascii(p)),
        (R::COLROW, D::INT2) => match int2_array(p)?[..] {
            [columns, rows] => Record::COLROW(columns, rows),
            _ => return Err("COLROW should have two values".into()),
        },
        (R::TEXTTYPE, D::INT2) => Record::TEXTTYPE(int2(p)?),
        (R::PRESENTATION, D::BITARRAY) => Record::PRESENTATION(bitarray(p)?),
        (R::STRING, D::ASCIISTRING) => Record::STRING(ascii(p)),
        (R::STRANS, D::BITARRAY) => Record::STRANS(bitarray(p)?),
        (R::MAG, D::REAL8) => Record::MAG(real8(p)?),
        (R::ANGLE, D::REAL8) => Record::ANGLE(real8(p)?),
        (R::PATHTYPE, D::INT2) => Record::PATHTYPE(PathType::try_from(int2(p)?)?),
        (R::BGNEXTN, D::INT4) => Record::BGNEXTN(int4(p)?),
        (R::ENDEXTN, D::INT4) => Record::ENDEXTN(int4(p)?),
        (R::PROPATTR, D::INT2) => Record::PROPATTR(int2(p)?),
        (R::PROPVALUE, D::ASCIISTRING) => Record::PROPVALUE(ascii(p)),
        (kind, datatype) => return Err(format!("Unsupported record: {kind:?} with {datatype:?}")),
    };
    Ok(record)
}

fn int2(p: &[u8]) -> Result<i16, String> {
    let bytes: [u8; 2] = p
        .try_into()
        .map_err(|_| format!("Wrong length ({} != sizeof(i16))", p.len()))?;
    Ok(i16::from_be_bytes(bytes))
}

fn int2_array(p: &[u8]) -> Result<Vec<i16>, String> {
    if p.len() % 2 != 0 {
        return Err(format!("Wrong length for int2 array ({})", p.len()));
    }
    Ok(p.chunks_exact(2)
        .map(|c| i16::from_be_bytes([c[0], c[1]]))
        .collect())
}

fn int4(p: &[u8]) -> Result<i32, String> {
    let bytes: [u8; 4] = p
        .try_into()
        .map_err(|_| format!("Wrong length ({} != sizeof(i32))", p.len()))?;
    Ok(i32::from_be_bytes(bytes))
}

fn int4_array(p: &[u8]) -> Result<Vec<i32>, String> {
    if p.len() % 4 != 0 {
        return Err(format!("Wrong length for int4 array ({})", p.len()));
    }
    Ok(p.chunks_exact(4)
        .map(|c| i32::from_be_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

fn bitarray(p: &[u8]) -> Result<u16, String> {
    int2(p).map(|v| v as u16)
}

fn ascii(p: &[u8]) -> String {
    let p = p.strip_suffix(&[0]).unwrap_or(p);
    String::from_utf8_lossy(p).into_owned()
}

fn real8(p: &[u8]) -> Result<f64, String> {
    let bytes: [u8; 8] = p
        .try_into()
        .map_err(|_| format!("Wrong length ({} != sizeof(f64))", p.len()))?;
    Ok(decode_real8(bytes))
}

fn points(p: &[u8]) -> Result<Vec<Point>, String> {
    if p.len() % (size_of::<i32>() * 2) != 0 {
        return Err("Missing Y coordinate".into());
    }
    Ok(int4_array(p)?
        .chunks_exact(2)
        .map(|c| Point::new(c[0], c[1]))
        .collect())
}

fn two_dates(p: &[u8]) -> Result<(NaiveDateTime, NaiveDateTime), String> {
    let values = int2_array(p)?;
    if values.len() != 12 {
        return Err(format!("Expected 12 date values, got {}", values.len()));
    }
    let first = date_from_gds_array(&values[..6]).unwrap_or_default();
    let second = date_from_gds_array(&values[6..]).unwrap_or_default();
    Ok((first, second))
}

fn date_from_gds_array(arr: &[i16]) -> Option<NaiveDateTime> {
    NaiveDate::from_ymd_opt(arr[0] as i32, arr[1] as u32, arr[2] as u32)?.and_hms_opt(
        arr[3] as u32,
        arr[4] as u32,
        arr[5] as u32,
    )
}

fn decode_real8(b: [u8; 8]) -> f64 {
    let sign = if b[0] & 0x80 != 0 { -1.0 } else { 1.0 };
    let exp = (b[0] & 0x7f) as i32 - 64;
    let mut mant = 0u64;
    for &x in &b[1..] {
        mant = (mant << 8) | x as u64;
    }
    sign * (mant as f64 / 2f64.powi(56)) * 16f64.powi(exp)
}
