use std::{cell::Cell, collections::HashSet, rc::Rc};

use gds::{Boundary, Edge, Point};
use gpui_kit::{Context, Entity, IntoElement, Render, Styled, Window, canvas};

use crate::{
    cell_view::CellView,
    grid, painter, ruler,
    toolbar::{DrawMode, Tool},
    viewport::Viewport,
};

#[derive(Debug, Default)]
pub struct Pointer {
    pub position: Option<Point>,
}

pub enum Placement {
    Draw {
        mode: DrawMode,
        layer: i16,
        anchor: Point,
    },
    Move {
        boundaries: Vec<Boundary>,
        anchor: Point,
    },
    Stretch {
        boundary: Boundary,
        side: Edge,
        position: i32,
    },
}

pub fn opposite_corner(anchor: Point, mouse: Point, snap_step: i64, square: bool) -> Point {
    let corner = grid::snap(mouse, snap_step);
    if !square {
        return corner;
    }
    let offset = corner - anchor;
    let side = offset.x.abs().max(offset.y.abs());
    let along = |distance: i32| if distance < 0 { -side } else { side };
    anchor + Point::new(along(offset.x), along(offset.y))
}

impl Placement {
    fn shapes(self, mouse: Point, snap_step: i64, square: bool) -> Vec<Boundary> {
        match self {
            Self::Draw { layer, anchor, .. } => Boundary::rectangle(
                layer,
                anchor,
                opposite_corner(anchor, mouse, snap_step, square),
            )
            .into_iter()
            .collect(),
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
            Self::Stretch {
                boundary,
                side,
                position,
            } => boundary
                .stretch(&side, position, snap_step as i32)
                .unwrap_or_else(|| vec![boundary]),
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
        let selected = matches!(
            self.placement,
            Placement::Move { .. } | Placement::Stretch { .. }
        );
        let erasing = matches!(
            self.placement,
            Placement::Draw {
                mode: DrawMode::Erase,
                ..
            }
        );
        let mouse = vp.screen_to_cell(window.mouse_position());
        let shapes = self
            .placement
            .shapes(mouse, self.snap_step, window.modifiers().shift);
        if erasing {
            painter::paint_eraser(window, &vp, &shapes);
            return;
        }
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
            if this.cell_view.read(cx).follows_pointer() {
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
        let cell_view = self.cell_view.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                if let Some(preview) = preview {
                    preview.paint(window);
                }
                let (mouse, straight) = (window.mouse_position(), window.modifiers().shift);
                let cell_view = cell_view.read(cx);
                if cell_view.tool() != Tool::Ruler
                    || cell_view.pointer().read(cx).position.is_none()
                {
                    return;
                }
                let db_unit = cell_view.db_unit(cx);
                if let Some(vp) = cell_view.viewport()
                    && let Some(snap) = cell_view.ruler_snap(cx, mouse, straight)
                {
                    let ruler = cell_view.ruler_to(snap.point);
                    ruler::paint(window, cx, bounds, &vp, ruler.as_slice(), db_unit);
                    ruler::paint_snap(window, &vp, snap);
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
                mode: DrawMode::Draw,
                layer: 11,
                anchor: Point::new(0, 0),
            }
            .shapes(mouse, 25, false)
        };
        let expected = Boundary::rectangle(11, Point::new(0, 0), Point::new(100, 50));
        assert_eq!(shapes(Point::new(104, 41)), Vec::from_iter(expected));
        assert!(shapes(Point::new(104, 3)).is_empty());
    }

    #[test]
    fn squares_take_the_longer_side_towards_the_mouse() {
        let anchor = Point::new(100, 100);
        let corner = |x, y| opposite_corner(anchor, Point::new(x, y), 25, true);
        assert_eq!(corner(204, 141), Point::new(200, 200));
        assert_eq!(corner(80, 251), Point::new(-50, 250));
        assert_eq!(corner(0, 99), Point::new(0, 200));
        assert_eq!(corner(60, 0), Point::new(0, 0));
        assert_eq!(corner(101, 99), anchor);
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
            placement.shapes(Point::new(31, 4), 25, false),
            [rectangle(28, 4), rectangle(75, 60)]
        );
    }
}
