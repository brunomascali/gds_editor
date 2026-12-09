use crate::library::GDSIILibrary;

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
