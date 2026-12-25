use std::rc::Rc;

use gds::{Boundary, Element, Point, Rect};
use gpui_kit::{IntoElement, ParentElement, Styled, canvas, div};

use crate::{
    rendering::{painter, viewport::Viewport},
    theme::layers::{self, LayerStyle},
};

const CELL: &[u8] = include_bytes!("../../testdata/AND2_X1.gds");
const OPACITY: f32 = 0.32;

#[derive(Clone)]
pub struct Backdrop {
    shapes: Rc<[Boundary]>,
    extents: Rect,
}

impl Backdrop {
    pub fn load() -> Option<Self> {
        let library = gds::parse(CELL).ok()?;
        let mut shapes: Vec<Boundary> = library
            .top_cell()?
            .elements
            .iter()
            .filter_map(|element| match element {
                Element::Boundary(shape) => Some(on_its_side(shape)),
                _ => None,
            })
            .collect();
        let corners = shapes.iter().flat_map(|shape| shape.coordinates.clone());
        let extents = Rect::around(corners)?;
        shapes.retain(|shape| is_drawn(shape.layer));
        Some(Self {
            shapes: shapes.into(),
            extents,
        })
    }

    pub fn element(&self) -> impl IntoElement + use<> {
        let Self { shapes, extents } = self.clone();
        div().absolute().inset_0().opacity(OPACITY).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    if let Some(viewport) = Viewport::cover(bounds, &extents) {
                        painter::paint_outlines(window, &viewport, &shapes);
                    }
                },
            )
            .size_full(),
        )
    }
}

fn is_drawn(layer: i16) -> bool {
    matches!(layers::style(layer), LayerStyle::Filled | LayerStyle::Cut)
        && !layers::HIDDEN_BY_DEFAULT.contains(&layer)
}

fn on_its_side(shape: &Boundary) -> Boundary {
    let mut shape = shape.clone();
    for corner in &mut shape.coordinates {
        *corner = Point::new(corner.y, -corner.x);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cell_is_drawn_wider_than_tall() {
        let backdrop = Backdrop::load().unwrap();
        let Rect { min, max } = backdrop.extents;
        assert!(!backdrop.shapes.is_empty());
        assert!(max.x - min.x > max.y - min.y);
    }
}
