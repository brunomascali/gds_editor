use std::{cell::Cell, collections::HashSet, rc::Rc};

use gds::{Boundary, Point};
use gpui_kit::{Context, Entity, IntoElement, Render, Styled, Window, canvas};

use crate::{cell_view::CellView, grid, painter, viewport::Viewport};

#[derive(Debug, Default)]
pub struct Pointer {
    pub position: Option<Point>,
}

pub enum Placement {
    Draw {
        layer: i16,
        anchor: Point,
    },
    Move {
        boundaries: Vec<Boundary>,
        anchor: Point,
    },
}

impl Placement {
    fn shapes(self, mouse: Point, snap_step: i64) -> Vec<Boundary> {
        match self {
            Self::Draw { layer, anchor } => {
                Boundary::rectangle(layer, anchor, grid::snap(mouse, snap_step))
                    .into_iter()
                    .collect()
            }
            Self::Move {
                mut boundaries,
                anchor,
            } => {
                let offset = grid::snap(mouse - anchor, snap_step);
                for boundary in &mut boundaries {
                    boundary.translate(offset);
                }
                boundaries
            }
        }
    }
}

pub struct Preview {
    pub placement: Placement,
    pub viewport: Rc<Cell<Option<Viewport>>>,
    pub highlighted_layers: HashSet<i16>,
    pub snap_step: i64,
}

impl Preview {
    fn paint(self, window: &mut Window) {
        let Some(vp) = self.viewport.get() else {
            return;
        };
        let selected = matches!(self.placement, Placement::Move { .. });
        let mouse = vp.screen_to_cell(window.mouse_position());
        let shapes = self.placement.shapes(mouse, self.snap_step);
        painter::paint_placement(window, &vp, &shapes, &self.highlighted_layers, selected);
    }
}

pub struct PlacementPreview {
    cell_view: Entity<CellView>,
}

impl PlacementPreview {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        let pointer = cell_view.read(cx).pointer().clone();
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        cx.observe(&pointer, |this, _, cx| {
            if this.cell_view.read(cx).is_placing() {
                cx.notify();
            }
        })
        .detach();
        Self { cell_view }
    }
}

impl Render for PlacementPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = self.cell_view.read(cx).preview(cx);
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if let Some(preview) = preview {
                    preview.paint(window);
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_snaps_the_corner_under_the_mouse() {
        let shapes = |mouse| {
            Placement::Draw {
                layer: 11,
                anchor: Point::new(0, 0),
            }
            .shapes(mouse, 25)
        };
        let expected = Boundary::rectangle(11, Point::new(0, 0), Point::new(100, 50));
        assert_eq!(shapes(Point::new(104, 41)), Vec::from_iter(expected));
        assert!(shapes(Point::new(104, 3)).is_empty());
    }

    #[test]
    fn moving_offsets_every_boundary_by_whole_steps() {
        let rectangle = |x, y| {
            let corner = Point::new(x, y);
            Boundary::rectangle(11, corner, corner + Point::new(10, 10)).unwrap()
        };
        let placement = Placement::Move {
            boundaries: vec![rectangle(3, 4), rectangle(50, 60)],
            anchor: Point::new(5, 5),
        };
        assert_eq!(
            placement.shapes(Point::new(31, 4), 25),
            [rectangle(28, 4), rectangle(75, 60)]
        );
    }
}
