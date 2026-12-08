use crate::path_type::PathType;

#[derive(Debug, Clone)]
pub struct GDSIIBoundary {
    pub layer: i16,
    pub datatype: i16,
    pub coordinates: Vec<(i32, i32)>,
}

impl GDSIIBoundary {
    pub fn new() -> Self {
        Self {
            layer: 0,
            datatype: 0,
            coordinates: vec![],
        }
    }

    pub fn set_layer(&mut self, layer: i16) {
        self.layer = layer;
    }

    pub fn set_datatype(&mut self, datatype: i16) {
        self.datatype = datatype;
    }

    pub fn set_coordinates(&mut self, coords: Vec<(i32, i32)>) {
        self.coordinates = coords;
    }
}

#[derive(Debug, Clone)]
pub struct GDSIISRef {
    pub cell: String,
    pub position: (i32, i32),
}

impl GDSIISRef {
    pub fn new() -> Self {
        Self {
            cell: String::new(),
            position: (0, 0),
        }
    }

    pub fn set_cell(&mut self, cell: String) {
        self.cell = cell;
    }

    pub fn set_position(&mut self, position: (i32, i32)) {
        self.position = position;
    }
}

#[derive(Debug, Clone)]
pub struct GDSIIPath {
    pub layer: i16,
    pub datatype: i16,
    pub path_type: PathType,
    pub width: i32,
    pub coordinates: Vec<(i32, i32)>,
}

impl GDSIIPath {
    pub fn new() -> Self {
        Self {
            layer: 0,
            datatype: 0,
            path_type: PathType::Flush,
            width: 0,
            coordinates: vec![],
        }
    }

    pub fn set_layer(&mut self, layer: i16) {
        self.layer = layer;
    }

    pub fn set_datatype(&mut self, datatype: i16) {
        self.datatype = datatype;
    }

    pub fn set_path_type(&mut self, path_type: PathType) {
        self.path_type = path_type;
    }

    pub fn set_width(&mut self, width: i32) {
        self.width = width;
    }

    pub fn set_coordinates(&mut self, coordinates: Vec<(i32, i32)>) {
        self.coordinates = coordinates;
    }
}

#[derive(Debug, Clone)]
pub struct GDSIIText {
    pub text: String,
    pub position: (i32, i32),
    pub text_type: i16,
    pub magnification: f64,
}

#[derive(Debug, Clone)]
pub enum GDSIIElement {
    Boundary(GDSIIBoundary),
    Path(GDSIIPath),
    SRef(GDSIISRef),
    Text(GDSIIText),
}
