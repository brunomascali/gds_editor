use std::{fs, io, path};

mod builder;
mod cell;
mod element;
mod library;
mod path_type;
mod point;
mod reader;
mod record;

pub use cell::Cell;
pub use element::{Boundary, Element, Path, SRef, Text};
pub use library::{Library, Rect};
pub use path_type::PathType;
pub use point::Point;

pub fn parse(bytes: &[u8]) -> io::Result<Library> {
    builder::build(reader::Reader::new(bytes)).map_err(io::Error::other)
}

pub fn read_file(path: impl AsRef<path::Path>) -> io::Result<Library> {
    parse(&fs::read(path)?)
}
