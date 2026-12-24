use chrono::NaiveDateTime;

use crate::{path_type::PathType, point::Point};

#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub(crate) enum RecordKind {
    HEADER = 0x00,
    BGNLIB = 0x01,
    LIBNAME = 0x02,
    UNITS = 0x03,
    ENDLIB = 0x04,
    BGNSTR = 0x05,
    STRNAME = 0x06,
    ENDSTR = 0x07,
    BOUNDARY = 0x08,
    PATH = 0x09,
    SREF = 0x0A,
    AREF = 0x0B,
    TEXT = 0x0C,
    LAYER = 0x0D,
    DATATYPE = 0x0E,
    WIDTH = 0x0F,
    XY = 0x10,
    ENDEL = 0x11,
    SNAME = 0x12,
    COLROW = 0x13,
    TEXTTYPE = 0x16,
    PRESENTATION = 0x17,
    STRING = 0x19,
    STRANS = 0x1A,
    MAG = 0x1B,
    ANGLE = 0x1C,
    PATHTYPE = 0x21,
    BGNEXTN = 0x30,
    ENDEXTN = 0x31,
    PROPATTR = 0x2B,
    PROPVALUE = 0x2C,
}

impl TryFrom<u8> for RecordKind {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x00 => Ok(RecordKind::HEADER),
            0x01 => Ok(RecordKind::BGNLIB),
            0x02 => Ok(RecordKind::LIBNAME),
            0x03 => Ok(RecordKind::UNITS),
            0x04 => Ok(RecordKind::ENDLIB),
            0x05 => Ok(RecordKind::BGNSTR),
            0x06 => Ok(RecordKind::STRNAME),
            0x07 => Ok(RecordKind::ENDSTR),
            0x08 => Ok(RecordKind::BOUNDARY),
            0x09 => Ok(RecordKind::PATH),
            0x0A => Ok(RecordKind::SREF),
            0x0B => Ok(RecordKind::AREF),
            0x0C => Ok(RecordKind::TEXT),
            0x0D => Ok(RecordKind::LAYER),
            0x0E => Ok(RecordKind::DATATYPE),
            0x0F => Ok(RecordKind::WIDTH),
            0x10 => Ok(RecordKind::XY),
            0x11 => Ok(RecordKind::ENDEL),
            0x12 => Ok(RecordKind::SNAME),
            0x13 => Ok(RecordKind::COLROW),
            0x16 => Ok(RecordKind::TEXTTYPE),
            0x17 => Ok(RecordKind::PRESENTATION),
            0x19 => Ok(RecordKind::STRING),
            0x1A => Ok(RecordKind::STRANS),
            0x1B => Ok(RecordKind::MAG),
            0x1C => Ok(RecordKind::ANGLE),
            0x21 => Ok(RecordKind::PATHTYPE),
            0x30 => Ok(RecordKind::BGNEXTN),
            0x31 => Ok(RecordKind::ENDEXTN),
            0x2B => Ok(RecordKind::PROPATTR),
            0x2C => Ok(RecordKind::PROPVALUE),
            _ => Err(format!("Invalid Record byte: {}", value)),
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub(crate) enum DataTypeKind {
    NODATA = 0x00,
    BITARRAY = 0x01,
    INT2 = 0x02,
    INT4 = 0x03,
    REAL8 = 0x05,
    ASCIISTRING = 0x06,
}

impl TryFrom<u8> for DataTypeKind {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x00 => Ok(DataTypeKind::NODATA),
            0x01 => Ok(DataTypeKind::BITARRAY),
            0x02 => Ok(DataTypeKind::INT2),
            0x03 => Ok(DataTypeKind::INT4),
            0x05 => Ok(DataTypeKind::REAL8),
            0x06 => Ok(DataTypeKind::ASCIISTRING),
            _ => Err(format!("Invalid Datatype byte: {}", value)),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Record {
    HEADER(i16),
    BGNLIB(NaiveDateTime, NaiveDateTime),
    LIBNAME(String),
    UNITS(f64, f64),
    ENDLIB,
    BGNSTR(NaiveDateTime, NaiveDateTime),
    STRNAME(String),
    ENDSTR,
    BOUNDARY,
    PATH,
    SREF,
    AREF,
    TEXT,
    LAYER(i16),
    DATATYPE(i16),
    WIDTH(i32),
    XY(Vec<Point>),
    ENDEL,
    SNAME(String),
    COLROW(i16, i16),
    TEXTTYPE(i16),
    PRESENTATION(u16),
    STRING(String),
    STRANS(u16),
    MAG(f64),
    ANGLE(f64),
    PATHTYPE(PathType),
    BGNEXTN(i32),
    ENDEXTN(i32),
    PROPATTR(i16),
    PROPVALUE(String),
}
