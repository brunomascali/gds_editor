use std::{fs, io, path};

mod boolean;
mod builder;
mod cell;
mod drc;
mod edge;
mod element;
mod enclosure;
mod encoder;
mod extension;
mod library;
mod lower;
mod path_type;
mod point;
mod reader;
mod record;
mod space;
mod units;
mod width;

pub use boolean::{BooleanOperation, combine};
pub use cell::Cell;
pub use drc::{EdgeRelation, Relation, RelationScanner, Rule, RuleFile, Scan};
pub use edge::{Direction, Edge, Orientation};
pub use element::{Boundary, Element, Path, SRef, Text};
pub use library::{Library, Rect};
pub use path_type::PathType;
pub use point::Point;
pub use units::{DbUnits, IntoDbUnits, Length, Nm, Um};

pub fn parse(bytes: &[u8]) -> io::Result<Library> {
    builder::build(reader::Reader::new(bytes)).map_err(io::Error::other)
}

pub fn read_file(path: impl AsRef<path::Path>) -> io::Result<Library> {
    parse(&fs::read(path)?)
}

pub fn write(library: &Library, out: impl io::Write) -> io::Result<()> {
    let mut encoder = encoder::Encoder::new(out);
    for record in lower::records(library) {
        encoder.write(&record)?;
    }
    Ok(())
}

pub fn write_file(path: impl AsRef<path::Path>, library: &Library) -> io::Result<()> {
    let mut file = io::BufWriter::new(fs::File::create(path)?);
    write(library, &mut file)?;
    io::Write::flush(&mut file)
}
