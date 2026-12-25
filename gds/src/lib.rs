use std::{fs, io, path};

mod boolean;
mod builder;
mod cell;
mod drc;
mod edge;
mod edit;
mod element;
mod encoder;
mod expand;
mod library;
mod lower;
mod netlist;
mod outline;
mod path_type;
mod point;
mod reader;
mod record;
mod stretch;
mod transform;
mod units;

pub use boolean::{BooleanOperation, combine};
pub use cell::Cell;
pub use drc::{EdgeRelation, Relation, RelationScanner, Rule, RuleFile, Scan, Sides, Wide};
pub use edge::{Direction, Edge, Orientation};
pub use edit::{Replacement, Turn};
pub use element::{Array, Boundary, Element, Path, Property, SRef, Text};
pub use library::{Library, Rect};
pub use netlist::{NetShape, Netlist, Transistor, TransistorKind};
pub use path_type::PathType;
pub use point::Point;
pub use transform::Transform;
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
    let mut bytes = vec![];
    write(library, &mut bytes)?;
    fs::write(path, bytes)
}
