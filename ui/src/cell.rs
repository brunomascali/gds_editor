use std::{
    cell::Cell,
    collections::{BTreeMap, HashSet},
    rc::Rc,
};

use gds::{Boundary, Library};
use gpui_kit::{
    ClickEvent, Context, Entity, InteractiveElement, ParentElement, PathBuilder, Render,
    StatefulInteractiveElement, Styled, canvas, div, prelude::IntoElement, px, rgb,
};

use crate::{colors, viewport::Viewport};

pub struct CellView {
    library: Entity<Library>,
    _cell_id: u64,
    viewport: Rc<Cell<Option<Viewport>>>,
    selected: HashSet<usize>,
}

impl CellView {
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        Self {
            library,
            _cell_id: 0,
            viewport: Rc::new(Cell::new(None)),
            selected: HashSet::new(),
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
        let selected = self.selected.clone();

        div()
            .id("cell-view")
            .size_full()
            .on_click(cx.listener(|this, event: &ClickEvent, _window, cx| {
                let Some(viewport) = this.viewport.get() else {
                    return;
                };
                let position = viewport.screen_to_cell(event.position());

                let mut clicked: Vec<(usize, &Boundary)> = this
                    .library
                    .read(cx)
                    .cell("AND2_X1")
                    .unwrap()
                    .elements
                    .iter()
                    .enumerate()
                    .filter_map(|(i, el)| match el {
                        gds::Element::Boundary(boundary) if boundary.contains(position) => {
                            Some((i, boundary))
                        }
                        _ => None,
                    })
                    .collect();
                clicked.sort_by_key(|(_, b)| b.area());

                if event.modifiers().shift {
                    if let Some((i, _)) = clicked.first() {
                        if this.selected.contains(i) {
                            this.selected.remove(i);
                        } else {
                            this.selected.insert(*i);
                        }
                    }
                } else {
                    this.selected.clear();
                    if let Some((i, _)) = clicked.first() {
                        this.selected.insert(*i);
                    }
                }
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
                        let mut highlight = PathBuilder::stroke(px(2.));
                        for (i, element) in elements.iter().enumerate() {
                            if let gds::Element::Boundary(boundary) = element {
                                let points: Vec<_> = boundary
                                    .coordinates
                                    .iter()
                                    .map(|&p| vp.cell_to_screen(p))
                                    .collect();
                                let Some((&first, rest)) = points.split_first() else {
                                    continue;
                                };

                                let path = layers
                                    .entry(boundary.layer)
                                    .or_insert_with(PathBuilder::fill);
                                path.move_to(first);
                                for &p in rest {
                                    path.line_to(p);
                                }
                                path.close();

                                if selected.contains(&i) {
                                    highlight.move_to(first);
                                    for &p in rest {
                                        highlight.line_to(p);
                                    }
                                    highlight.close();
                                }
                            }
                        }

                        for (layer, path) in layers {
                            if let Ok(path) = path.build() {
                                window.paint_path(path, colors::layer_color(layer));
                            }
                        }

                        if !selected.is_empty()
                            && let Ok(path) = highlight.build()
                        {
                            window.paint_path(path, rgb(colors::SELECTION));
                        }
                    },
                )
                .size_full(),
            )
    }
}
