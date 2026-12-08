use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

use crate::{
    cell::GDSIICell,
    datatype::DataTypeKind,
    date_from_gds_array,
    element::{
        GDSIIBoundary,
        GDSIIElement::{self},
        GDSIIPath, GDSIISRef, GDSIIText,
    },
    gds_real8,
    library::GDSIILibrary,
    path_type::PathType,
    record::RecordKind,
};

pub struct GDSIIParser {
    gdsii: GDSII,

    data: Vec<u8>,
    i: usize,

    gdsii_library: Option<GDSIILibrary>,
    gdsii_cell: Option<GDSIICell>,
    gdsii_element: Option<GDSIIElement>,
}

impl GDSIIParser {
    pub fn parse(file: impl AsRef<Path>) -> io::Result<GDSII> {
        let data = Self::read_file(file)?;

        let mut parser = GDSIIParser {
            gdsii: GDSII::new(),
            data,
            i: 0,
            gdsii_library: None,
            gdsii_cell: None,
            gdsii_element: None,
        };

        while parser.i + 4 < parser.data.len() {
            let start = parser.i;
            let total = parser.read_int2(2).map_err(io::Error::other)? as u16 as usize;
            if total < 4 {
                break;
            }
            let length = total - 4;

            let record_kind = parser.read_byte().map_err(|err| io::Error::other(err))?;
            let record_kind = RecordKind::try_from(record_kind)
                .map_err(|err| io::Error::new(io::ErrorKind::Other, err))?;

            let datatype_kind = parser.read_byte().map_err(|err| io::Error::other(err))?;
            let datatype_kind = DataTypeKind::try_from(datatype_kind)
                .map_err(|err| io::Error::new(io::ErrorKind::Other, err))?;

            parser
                .parse_record(length, record_kind, datatype_kind)
                .map_err(io::Error::other)?;

            parser.i = start + total;

            if matches!(record_kind, RecordKind::ENDLIB) {
                break;
            }
        }

        Ok(parser.gdsii)
    }

    pub fn parse_record(
        &mut self,
        length: usize,
        record_kind: RecordKind,
        datatype_kind: DataTypeKind,
    ) -> Result<(), String> {
        match (record_kind, datatype_kind) {
            (RecordKind::HEADER, DataTypeKind::INT2) => {
                let version = self.read_int2(length)?;
                self.gdsii.set_version(version);
            }
            (RecordKind::BGNLIB, DataTypeKind::INT2) => {
                let last_modified = self.read_int2_n(length, 6)?;
                let last_access = self.read_int2_n(length, 6)?;
                let _last_modified = date_from_gds_array(&last_modified).unwrap();
                let _last_access = date_from_gds_array(&last_access).unwrap();

                self.gdsii_library = Some(GDSIILibrary {
                    name: "".into(),
                    user_unit: 0.0,
                    db_unit: 0.0,
                    cells: vec![],
                });
            }
            (RecordKind::LIBNAME, DataTypeKind::ASCIISTRING) => {
                let library_name = self.read_asciistring(length)?;
                let library = self.gdsii_library.as_mut().ok_or("UNITS before BGNLIB")?;
                library.set_name(library_name);
            }
            (RecordKind::UNITS, DataTypeKind::REAL8) => {
                if length != 16 {
                    return Err("UNITS should have length 16".into());
                }
                let user_unit = self.read_real8(8)?;
                let db_unit = self.read_real8(8)?;
                let library = self.gdsii_library.as_mut().ok_or("UNITS before BGNLIB")?;
                library.set_user_unit(user_unit);
                library.set_db_unit(db_unit);
            }
            (RecordKind::BGNSTR, DataTypeKind::INT2) => {
                let creation = self.read_int2_n(length, 6)?;
                let last_modification = self.read_int2_n(length, 6)?;

                let _creation = date_from_gds_array(&creation).unwrap();
                let _last_modification = date_from_gds_array(&last_modification).unwrap();
                self.gdsii_cell = Some(GDSIICell {
                    name: "".into(),
                    elements: vec![],
                });
            }
            (RecordKind::STRNAME, DataTypeKind::ASCIISTRING) => {
                let cell_name = self.read_asciistring(length)?;

                if let Some(GDSIICell { name, .. }) = self.gdsii_cell.as_mut() {
                    *name = cell_name;
                }
            }
            (RecordKind::BOUNDARY, DataTypeKind::NODATA) => {
                self.gdsii_element = Some(GDSIIElement::Boundary(GDSIIBoundary {
                    layer: 0,
                    datatype: 0,
                    coordinates: vec![],
                }));
            }
            (RecordKind::LAYER, DataTypeKind::INT2) => {
                let layer_number = self.read_int2(length)?;
                if let Some(GDSIIElement::Boundary(GDSIIBoundary { layer, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *layer = layer_number;
                }
            }
            (RecordKind::DATATYPE, DataTypeKind::INT2) => {
                let datatype_number = self.read_int2(length)?;
                if let Some(GDSIIElement::Boundary(GDSIIBoundary { datatype, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *datatype = datatype_number;
                }
            }
            (RecordKind::XY, DataTypeKind::INT4) => {
                if length % (size_of::<i32>() * 2) != 0 {
                    return Err("Missing Y coordinate".into());
                }
                let coords = self.read_int4_n(length)?;
                for coord in coords.iter().as_slice().chunks(2) {
                    let coord = (coord[0], coord[1]);
                    match self.gdsii_element.as_mut() {
                        Some(GDSIIElement::Boundary(GDSIIBoundary { coordinates, .. })) => {
                            coordinates.push(coord);
                        }
                        Some(GDSIIElement::SRef(GDSIISRef { position, .. })) => {
                            *position = coord;
                        }
                        Some(GDSIIElement::Path(GDSIIPath { coordinates, .. })) => {
                            coordinates.push(coord);
                        }
                        Some(GDSIIElement::Text(GDSIIText { position, .. })) => {
                            *position = coord;
                        }
                        _ => todo!(),
                    }
                }
            }
            (RecordKind::ENDEL, DataTypeKind::NODATA) => {
                let element = self
                    .gdsii_element
                    .take()
                    .ok_or("Missing element start".to_string())?;

                self.gdsii_cell
                    .as_mut()
                    .ok_or("No cell to add element".to_string())?
                    .add_element(element);
            }
            (RecordKind::ENDSTR, DataTypeKind::NODATA) => {
                let cell = self
                    .gdsii_cell
                    .take()
                    .ok_or("Missing cell start".to_string())?;

                self.gdsii_library
                    .as_mut()
                    .ok_or("No library to add cell".to_string())?
                    .add_cell(cell);
            }
            (RecordKind::SREF, DataTypeKind::NODATA) => {
                self.gdsii_element = Some(GDSIIElement::SRef(GDSIISRef {
                    cell: String::new(),
                    position: (0, 0),
                }))
            }
            (RecordKind::SNAME, DataTypeKind::ASCIISTRING) => {
                let cell_name = self.read_asciistring(length)?;
                if let Some(GDSIIElement::SRef(GDSIISRef { cell, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *cell = cell_name;
                }
            }
            (RecordKind::PATH, DataTypeKind::NODATA) => {
                self.gdsii_element = Some(GDSIIElement::Path(GDSIIPath {
                    layer: 0,
                    datatype: 0,
                    path_type: PathType::HalfSquare,
                    width: 0,
                    coordinates: vec![],
                }))
            }
            (RecordKind::PATHTYPE, DataTypeKind::INT2) => {
                let path_type_ = PathType::from(self.read_int2(length)?);
                if let Some(GDSIIElement::Path(GDSIIPath { path_type, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *path_type = path_type_;
                }
            }
            (RecordKind::WIDTH, DataTypeKind::INT4) => {
                let w = self.read_int4(length)?;
                if let Some(GDSIIElement::Path(GDSIIPath { width, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *width = w;
                }
            }
            (RecordKind::PROPATTR, DataTypeKind::INT2) => {
                self.read_int2(length)?;
            }
            (RecordKind::PROPVALUE, DataTypeKind::ASCIISTRING) => {
                self.read_asciistring(length)?;
            }
            (RecordKind::ENDLIB, DataTypeKind::NODATA) => {
                let library = self
                    .gdsii_library
                    .take()
                    .ok_or("No library to end".to_string())?;
                self.gdsii.set_library(library);
            }
            (RecordKind::TEXT, DataTypeKind::NODATA) => {
                self.gdsii_element = Some(GDSIIElement::Text(GDSIIText {
                    text: "".into(),
                    position: (0, 0),
                    text_type: 0,
                    magnification: 1.0,
                }));
            }
            (RecordKind::STRING, DataTypeKind::ASCIISTRING) => {
                let s = self.read_asciistring(length)?;
                if let Some(GDSIIElement::Text(GDSIIText { text: string, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *string = s;
                }
            }
            (RecordKind::TEXTTYPE, DataTypeKind::INT2) => {
                let t = self.read_int2(length)?;
                if let Some(GDSIIElement::Text(GDSIIText { text_type, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *text_type = t;
                }
            }
            (RecordKind::PRESENTATION, DataTypeKind::BITARRAY) => {
                self.read_asciistring(2)?;
                self.read_asciistring(2)?;
                self.read_asciistring(2)?;
            }
            (RecordKind::STRANS, DataTypeKind::BITARRAY) => {
                self.read_int2(2)?;
            }
            (RecordKind::MAG, DataTypeKind::REAL8) => {
                let m = self.read_real8(length)?;
                if let Some(GDSIIElement::Text(GDSIIText { magnification, .. })) =
                    self.gdsii_element.as_mut()
                {
                    *magnification = m;
                }
            }
            a => unimplemented!("{:?}", a),
        }

        Ok(())
    }

    pub fn read_byte(&mut self) -> Result<u8, String> {
        if self.i >= self.data.len() {
            return Err("Out of bounds read (byte)".into());
        }

        let number = self.data[self.i];
        self.i += size_of::<u8>();
        Ok(number)
    }

    pub fn read_int2(&mut self, length: usize) -> Result<i16, String> {
        if self.i + 1 >= self.data.len() {
            return Err("Out of bounds read (int2)".into());
        }
        if length != size_of::<i16>() {
            return Err(format!("Wrong length ({} != sizeof(i16))", length));
        }
        let number = Ok(i16::from_be_bytes([
            self.data[self.i],
            self.data[self.i + 1],
        ]));
        self.i += size_of::<i16>();
        number
    }

    pub fn read_int2_n(&mut self, length: usize, n: usize) -> Result<Vec<i16>, String> {
        if self.i + size_of::<i16>() * n >= self.data.len() {
            return Err("Out of bounds read (int2)".into());
        }
        if length % size_of::<i16>() != 0 {
            return Err(format!("Wrong length for int2 array ({})", length));
        }

        let mut numbers = vec![];
        for _ in 0..n {
            let number = self.read_int2(2)?;
            numbers.push(number);
        }

        Ok(numbers)
    }

    pub fn read_int4(&mut self, length: usize) -> Result<i32, String> {
        if self.i + 3 >= self.data.len() {
            return Err("Out of bounds read (int4)".into());
        }
        if length != size_of::<i32>() {
            return Err(format!("Wrong length ({} != sizeof(i32))", length));
        }
        let number = Ok(i32::from_be_bytes([
            self.data[self.i],
            self.data[self.i + 1],
            self.data[self.i + 2],
            self.data[self.i + 3],
        ]));
        self.i += size_of::<i32>();
        number
    }

    pub fn read_int4_n(&mut self, length: usize) -> Result<Vec<i32>, String> {
        if self.i + length >= self.data.len() {
            return Err("Out of bounds read (int4)".into());
        }
        if length % size_of::<i32>() != 0 {
            return Err(format!("Wrong length for int4 array ({})", length));
        }

        let mut numbers = vec![];
        let n = length / 4;
        for _ in 0..n {
            let number = self.read_int4(4)?;
            numbers.push(number);
        }

        Ok(numbers)
    }

    pub fn read_asciistring(&mut self, length: usize) -> Result<String, String> {
        if self.i + length >= self.data.len() {
            return Err("Out of bounds read (asciistring)".into());
        }
        let bytes = &self.data[self.i..self.i + length];
        let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
        let s = String::from_utf8_lossy(bytes).to_string();
        self.i += length;
        Ok(s)
    }

    pub fn read_real8(&mut self, length: usize) -> Result<f64, String> {
        if length != size_of::<f64>() {
            return Err(format!("Wrong length ({} != sizeof(f64))", length));
        }
        let number = gds_real8([
            self.data[self.i],
            self.data[self.i + 1],
            self.data[self.i + 2],
            self.data[self.i + 3],
            self.data[self.i + 4],
            self.data[self.i + 5],
            self.data[self.i + 6],
            self.data[self.i + 7],
        ]);
        self.i += size_of::<f64>();
        Ok(number)
    }

    fn read_file(file: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        let mut f = File::open(file)?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)?;
        Ok(buf)
    }
}

#[derive(Debug)]
pub struct GDSII {
    pub version: i16,
    pub library: GDSIILibrary,
}

impl GDSII {
    pub fn new() -> Self {
        Self {
            version: 0,
            library: GDSIILibrary::new(),
        }
    }

    pub fn set_version(&mut self, version: i16) {
        self.version = version;
    }

    pub fn set_library(&mut self, library: GDSIILibrary) {
        self.library = library;
    }
}

#[test]
pub fn can_read() {
    let gdsii = GDSIIParser::parse("inv.gds").unwrap();
    println!("{:?}", gdsii);
    assert!(false);
}
