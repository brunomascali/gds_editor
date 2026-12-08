#[repr(u8)]
#[derive(Debug, Clone, Copy)]
pub enum DataTypeKind {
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

#[derive(Debug)]
pub enum DataType {
    NODATA,
    BITARRAY(Vec<u8>),
    INT2(i16),
    INT4(i32),
    REAL8(f64),
    ASCIISTRING(String),
}
