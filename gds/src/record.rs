use chrono::NaiveDateTime;

use crate::path_type::PathType;

#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub enum RecordKind {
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
            0x2B => Ok(RecordKind::PROPATTR),
            0x2C => Ok(RecordKind::PROPVALUE),
            _ => Err(format!("Invalid Record byte: {}", value)),
        }
    }
}

#[derive(Debug)]
pub enum Record {
    HEADER(i16),
    BGNLIB(NaiveDateTime, NaiveDateTime),
    LIBNAME(String),
    UNITS(f64, f64),
    BGNSTR(NaiveDateTime, NaiveDateTime),
    STRNAME(String),
    BOUNDARY,
    LAYERNUMBER(i16),
    DATATYPE(i16),
    XY(Vec<(i32, i32)>),
    ENDEL,
    ENDSTR,
    SREF,
    SNAME(String),
    PATH,
    PATHTYPE(PathType),
    WIDTH(i32),
    PROPATTR(i16),
    PROPVALUE(String),
    ENDLIB,
}
