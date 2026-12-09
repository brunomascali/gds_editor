//! Flattening of the cell hierarchy into shapes and labels.

use std::collections::HashSet;

use gdsii::{cell::GDSIICell, element::GDSIIElement, library::GDSIILibrary};

use super::{LayerKey, Label, path::path_to_polygon};

/// Max SREF nesting depth; protects against cyclic references in a broken file.
const MAX_DEPTH: usize = 64;

/// One flattened polygon in world (database) units, hierarchy already applied.
/// Closed ring; the last point is NOT a repeat of the first.
pub struct Shape {
    pub key: LayerKey,
    pub points: Vec<[f64; 2]>,
}

/// What `flatten` collects.
#[derive(Default)]
pub(super) struct Flat {
    pub(super) shapes: Vec<Shape>,
    pub(super) labels: Vec<Label>,
}

/// Cells that no SREF refers to.
pub fn top_cells(library: &GDSIILibrary) -> Vec<String> {
    let referenced: HashSet<&str> = library
        .cells
        .iter()
        .flat_map(|c| c.elements.iter())
        .filter_map(|e| match e {
            GDSIIElement::SRef(s) => Some(s.cell.as_str()),
            _ => None,
        })
        .collect();

    library
        .cells
        .iter()
        .filter(|c| !referenced.contains(c.name.as_str()))
        .map(|c| c.name.clone())
        .collect()
}

fn find_cell<'a>(library: &'a GDSIILibrary, name: &str) -> Option<&'a GDSIICell> {
    library.cells.iter().find(|c| c.name == name)
}

/// Recursively collects the shapes of `cell_name`, translated by `offset`.
/// TODO: STRANS / ANGLE / MAG once the parser reads them (needs a full affine transform).
pub(super) fn flatten(
    library: &GDSIILibrary,
    cell_name: &str,
    offset: [f64; 2],
    depth: usize,
    out: &mut Flat,
) {
    if depth > MAX_DEPTH {
        eprintln!("SREF depth limit reached at cell {cell_name:?} (cyclic reference?)");
        return;
    }
    let Some(cell) = find_cell(library, cell_name) else {
        eprintln!("SREF to unknown cell {cell_name:?}");
        return;
    };

    let tr = |&(x, y): &(i32, i32)| [x as f64 + offset[0], y as f64 + offset[1]];

    for element in &cell.elements {
        match element {
            GDSIIElement::Boundary(b) => {
                let mut points: Vec<[f64; 2]> = b.coordinates.iter().map(tr).collect();
                if points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                out.shapes.push(Shape {
                    key: LayerKey {
                        layer: b.layer,
                        datatype: b.datatype,
                    },
                    points,
                });
            }
            GDSIIElement::Path(p) => {
                let centerline: Vec<[f64; 2]> = p.coordinates.iter().map(tr).collect();
                if let Some(points) = path_to_polygon(p, &centerline) {
                    out.shapes.push(Shape {
                        key: LayerKey {
                            layer: p.layer,
                            datatype: p.datatype,
                        },
                        points,
                    });
                }
            }
            GDSIIElement::SRef(s) => {
                let o = [
                    offset[0] + s.position.0 as f64,
                    offset[1] + s.position.1 as f64,
                ];
                flatten(library, &s.cell, o, depth + 1, out);
            }
            GDSIIElement::Text(t) => {
                out.labels.push(Label {
                    text: t.text.clone(),
                    position: tr(&t.position),
                    magnification: t.magnification,
                    text_type: t.text_type,
                });
            }
        }
    }
}
