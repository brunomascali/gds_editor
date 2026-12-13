use std::{cell::Cell, collections::BTreeMap, rc::Rc};

use gds::Library;
use gpui_kit::{
    ClickEvent, Context, Entity, InteractiveElement, ParentElement, PathBuilder, Render,
    StatefulInteractiveElement, Styled, canvas, div, prelude::IntoElement,
};

use crate::{colors, viewport::Viewport};

pub struct CellView {
    library: Entity<Library>,
    cell_id: u64,
    viewport: Rc<Cell<Option<Viewport>>>,
}

impl CellView {
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        Self {
            library,
            cell_id: 0,
            viewport: Rc::new(Cell::new(None)),
        }
    }
}

impl Render for CellView {
    fn render(
        &mut self,
        _window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::prelude::Context<Self>,
    ) -> impl IntoElement {
        let library = self.library.read(cx);
        let extents = library.cell_extents("AND2_X1");
        let elements = library.cell("AND2_X1").unwrap().elements.clone();
        let viewport = self.viewport.clone();

        div()
            .id("cell-view")
            .size_full()
            .on_click(cx.listener(|this, event: &ClickEvent, _window, cx| {
                let Some(viewport) = this.viewport.get() else {
                    return;
                };
                let position = viewport.screen_to_cell(event.position());

                let clicked_polygon = this
                    .library
                    .read(cx)
                    .cell("AND2_X1")
                    .unwrap()
                    .elements
                    .iter()
                    .filter_map(|el| match el {
                        gds::Element::Boundary(boundary) if boundary.contains(position) => {
                            Some(boundary)
                        }
                        _ => None,
                    })
                    .min_by_key(|boundary| boundary.area());

                println!("clicked on {:?} polygon", clicked_polygon);

                cx.notify();
            }))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, _| {
                        let Some(vp) = Viewport::fit(bounds, &extents, 0.9) else {
                            viewport.set(None);
                            return;
                        };
                        viewport.set(Some(vp));

                        let mut layers: BTreeMap<i16, PathBuilder> = BTreeMap::new();
                        for element in &elements {
                            if let gds::Element::Boundary(boundary) = element {
                                let mut points =
                                    boundary.coordinates.iter().map(|&p| vp.cell_to_screen(p));
                                if let Some(first) = points.next() {
                                    let path = layers
                                        .entry(boundary.layer)
                                        .or_insert_with(PathBuilder::fill);
                                    path.move_to(first);
                                    for p in points {
                                        path.line_to(p);
                                    }
                                    path.close();
                                }
                            }
                        }

                        for (layer, path) in layers {
                            if let Ok(path) = path.build() {
                                window.paint_path(path, colors::layer_color(layer));
                            }
                        }
                    },
                )
                .size_full(),
            )
    }
}
