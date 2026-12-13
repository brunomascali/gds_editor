use std::{
    cell::Cell,
    collections::{BTreeMap, HashSet},
    fs::File,
    rc::Rc,
};

use gds::{Boundary, Library, Rect};
use gpui_kit::{
    ClickEvent, Context, Entity, FocusHandle, InteractiveElement, KeyDownEvent, ParentElement,
    PathBuilder, Render, ScrollEvent, StatefulInteractiveElement, Styled, canvas, div,
    prelude::IntoElement, px, rgb,
};

use crate::{action::Action, colors, viewport::Viewport};

pub struct CellView {
    library: Entity<Library>,
    _cell_id: u64,
    viewport: Rc<Cell<Option<Viewport>>>,
    selected: HashSet<usize>,
    focus_handle: FocusHandle,
    actions: Vec<Action>,
    extents: Rect,
}

impl CellView {
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        let extents = library.read(cx).cell_extents("AND2_X1");
        Self {
            library,
            _cell_id: 0,
            viewport: Rc::new(Cell::new(None)),
            selected: HashSet::new(),
            focus_handle: cx.focus_handle(),
            actions: vec![],
            extents,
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
        let extents = self.extents.clone();
        let elements = library.cell("AND2_X1").unwrap().elements.clone();
        let viewport = self.viewport.clone();
        let selected = self.selected.clone();

        div()
            .id("cell-view")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                window.focus(&this.focus_handle, cx);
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
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                let Some(mut vp) = this.viewport.get() else {
                    return;
                };
                let dy = event.delta.pixel_delta(px(20.)).y.as_f32();
                vp.zoom_at(event.position, (dy * 0.002).exp());
                this.viewport.set(Some(vp));
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                match event.keystroke.key.as_str() {
                    "delete" => {
                        let mut indices: Vec<usize> = this.selected.drain().collect();
                        indices.sort_unstable_by(|a, b| b.cmp(a));

                        this.library.update(cx, |library, cx| {
                            let Some(cell) = library.cell_mut("AND2_X1") else {
                                return;
                            };

                            if indices.len() == 1 {
                                let index = *indices.first().unwrap();
                                let element = cell.remove_element(index);
                                this.actions.push(Action::DeleteElement { index, element });
                            } else if indices.len() > 1 {
                                let elements = cell.remove_elements(indices.clone());
                                this.actions
                                    .push(Action::DeleteElements { indices, elements });
                            }
                            cx.notify();
                        });
                    }
                    "f" => {
                        this.viewport.set(None);
                        cx.notify();
                    }
                    "s" if event.keystroke.modifiers.control => {
                        let mut f = File::create("testdata/TEST.gds").unwrap();
                        gds::write(&this.library.read(cx), &mut f).unwrap();
                        println!("saving...");
                    }
                    "z" if event.keystroke.modifiers.control => {
                        let Some(action) = this.actions.pop() else {
                            return;
                        };
                        this.selected.clear();

                        this.library.update(cx, |library, cx| {
                            let cell = library.cell_mut("AND2_X1").unwrap();
                            match action {
                                Action::DeleteElement { index, element } => {
                                    cell.add_element(index, element);
                                }
                                Action::DeleteElements { indices, elements } => {
                                    cell.add_elements(indices, elements);
                                }
                            };
                            cx.notify();
                        });
                    }
                    c => println!("key: {}", c),
                }
            }))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, _| {
                        let vp = match viewport.get() {
                            Some(vp) => vp,
                            None => {
                                let Some(vp) = Viewport::fit(bounds, &extents, 0.9) else {
                                    return;
                                };
                                viewport.set(Some(vp));
                                vp
                            }
                        };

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
