use std::{
    cell::Cell,
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
};

use gds::{Library, Rect};
use gpui_kit::{
    App, ClickEvent, Context, Entity, FocusHandle, InteractiveElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement, PathBuilder, Pixels, Point, Render, ScrollEvent,
    StatefulInteractiveElement, Styled, Window, canvas, div, prelude::IntoElement, px, rgb,
};

use crate::{action::Action, colors, grid, toolbar::Tool, viewport::Viewport};

const PAN_THRESHOLD: f32 = 6.0;

pub struct CellView {
    library: Entity<Library>,
    current_cell: String,

    viewport: Rc<Cell<Option<Viewport>>>,
    selected: HashSet<usize>,
    hovered: Option<usize>,
    /// Cell-space point where the current move started (Move tool only).
    move_anchor: Option<gds::Point>,
    focus_handle: FocusHandle,
    actions: Vec<Action>,
    extents: Rect,

    start_mouse: Option<Point<Pixels>>,
    press_position: Option<Point<Pixels>>,
    panning: bool,
    current_tool: Tool,

    path: Option<PathBuf>,
}

impl CellView {
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        let current_cell = library.read(cx).cells.first().unwrap().name.clone();
        let extents = library.read(cx).cell_extents(&current_cell);
        Self {
            library,
            current_cell,
            viewport: Rc::new(Cell::new(None)),
            selected: HashSet::new(),
            hovered: None,
            move_anchor: None,
            focus_handle: cx.focus_handle(),
            actions: vec![],
            extents,
            start_mouse: None,
            press_position: None,
            panning: false,
            current_tool: Tool::Select,
            path: None,
        }
    }

    pub fn get_cell<'a>(&self, cx: &'a App) -> &'a gds::Cell {
        self.library.read(cx).cell(&self.current_cell).unwrap()
    }

    pub fn tool(&self) -> Tool {
        self.current_tool
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.current_tool = tool;
        self.move_anchor = None;
        println!("Selecting tool: {:?}", tool);
        cx.notify();
    }

    pub fn set_path(&mut self, path: PathBuf) {
        self.path = Some(path);
    }

    pub fn delete_polygon(&mut self, cx: &mut Context<Self>) {
        let mut indices: Vec<usize> = self.selected.drain().collect();
        indices.sort_unstable_by(|a, b| b.cmp(a));

        self.library.update(cx, |library, cx| {
            let Some(cell) = library.cell_mut(&self.current_cell) else {
                return;
            };

            if indices.len() == 1 {
                let index = *indices.first().unwrap();
                let element = cell.remove_element(index);
                self.actions.push(Action::DeleteElement { index, element });
            } else if indices.len() > 1 {
                let elements = cell.remove_elements(indices.clone());
                self.actions
                    .push(Action::DeleteElements { indices, elements });
            }
            cx.notify();
        });
    }

    pub fn move_around(&mut self, cx: &mut Context<Self>, event: &MouseMoveEvent) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };

        if !self.panning {
            let Some(press) = self.press_position else {
                return;
            };
            let moved = event.position - press;
            if moved.x.as_f32().hypot(moved.y.as_f32()) < PAN_THRESHOLD {
                return;
            }
            self.panning = true;
            self.start_mouse = Some(press);
        }

        let last = self
            .start_mouse
            .replace(event.position)
            .unwrap_or(event.position);

        vp.off_x += (event.position.x - last.x).as_f32();
        vp.off_y += (event.position.y - last.y).as_f32();
        self.viewport.set(Some(vp));
        cx.notify();
    }

    pub fn save(&self, cx: &mut Context<Self>) {
        let library = self.library.clone().read(cx);
        let path = Path::new("./AND2_X1.gds");
        match gds::write_file(path, library) {
            Ok(_) => println!(
                "Saving {}",
                path.canonicalize().unwrap().into_string().unwrap(),
            ),
            Err(_) => println!("Error saving"),
        }
    }

    pub fn fit_to_screen(&self, cx: &mut Context<Self>) {
        self.viewport.set(None);
        cx.notify();
    }

    pub fn zoom(&mut self, cx: &mut Context<Self>, event: &ScrollEvent) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };
        let dy = event.delta.pixel_delta(px(20.)).y.as_f32();
        vp.zoom_at(event.position, (dy * 0.002).exp());
        self.viewport.set(Some(vp));
        cx.notify();
    }

    pub fn handle_click(
        &mut self,
        cx: &mut Context<Self>,
        event: &ClickEvent,
        window: &mut Window,
    ) {
        window.focus(&self.focus_handle, cx);
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        let position = viewport.screen_to_cell(event.position());
        let clicked = self.get_cell(cx).smallest_boundary_at(position);

        if event.modifiers().shift {
            if let Some(i) = clicked
                && !self.selected.remove(&i)
            {
                self.selected.insert(i);
            }
        } else {
            self.selected.clear();
            self.selected.extend(clicked);
        }
        cx.notify();
    }

    pub fn move_polygon(
        &mut self,
        cx: &mut Context<Self>,
        event: &MouseMoveEvent,
        window: &mut Window,
    ) {
        window.focus(&self.focus_handle, cx);
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        if self.selected.is_empty() {
            self.move_anchor = None;
            return;
        }

        self.move_anchor
            .get_or_insert_with(|| viewport.screen_to_cell(event.position));
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(action) = self.actions.pop() else {
            return;
        };
        self.selected.clear();

        self.library.update(cx, |library, cx| {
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

    pub fn update_hover(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let hovered = self.viewport.get().and_then(|viewport| {
            let point = viewport.screen_to_cell(position);
            self.get_cell(cx).smallest_boundary_at(point)
        });
        if hovered != self.hovered {
            self.hovered = hovered;
            cx.notify();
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
        let hovered = self.hovered.filter(|i| !selected.contains(i));
        let move_anchor = match self.tool() {
            Tool::Move => self.move_anchor,
            _ => None,
        };

        div()
            .id("cell-view")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, _cx| {
                    this.press_position = Some(event.position);
                    this.start_mouse = None;
                    this.panning = false;
                }),
            )
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                if std::mem::take(&mut this.panning) {
                    return;
                }
                this.handle_click(cx, event, window)
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if event.dragging() {
                    this.move_around(cx, event);
                } else {
                    this.update_hover(cx, event.position);
                }
                if this.tool() == Tool::Move {
                    this.move_polygon(cx, event, window);
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| this.zoom(cx, event)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                match event.keystroke.key.as_str() {
                    "delete" => this.delete_polygon(cx),
                    "f" => this.fit_to_screen(cx),
                    "s" if event.keystroke.modifiers.control => this.save(cx),
                    "z" if event.keystroke.modifiers.control => this.undo(cx),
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

                        grid::paint(window, bounds, &vp);

                        let move_offset = move_anchor
                            .map(|anchor| vp.screen_to_cell(window.mouse_position()) - anchor)
                            .unwrap_or_default();

                        let mut layers: BTreeMap<i16, PathBuilder> = BTreeMap::new();
                        let mut highlight = PathBuilder::stroke(px(2.));
                        let mut hover = PathBuilder::stroke(px(1.5));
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
                                    let mut moved = boundary
                                        .coordinates
                                        .iter()
                                        .map(|&p| vp.cell_to_screen(p + move_offset));
                                    if let Some(first) = moved.next() {
                                        highlight.move_to(first);
                                        for p in moved {
                                            highlight.line_to(p);
                                        }
                                        highlight.close();
                                    }
                                } else if hovered == Some(i) {
                                    hover.move_to(first);
                                    for &p in rest {
                                        hover.line_to(p);
                                    }
                                    hover.close();
                                }
                            }
                        }

                        for (layer, path) in layers {
                            if let Ok(path) = path.build() {
                                window.paint_path(path, colors::layer_color(layer));
                            }
                        }

                        if hovered.is_some()
                            && let Ok(path) = hover.build()
                        {
                            window.paint_path(path, colors::hover_color());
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
