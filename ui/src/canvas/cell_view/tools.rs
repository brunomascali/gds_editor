use std::collections::HashSet;

use gds::Element;
use gpui_kit::{App, Context, Pixels, Point};

use crate::{
    canvas::cell_view::CellView,
    editing::{
        action::Action,
        placement::{Carried, Edit, Placement, Preview, opposite_corner},
        ruler::{self, Ruler, Snap},
        stretch::Grip,
        tool::{DrawMode, Tool},
    },
    rendering::grid,
};

impl CellView {
    pub fn is_placing(&self) -> bool {
        self.draw_anchor.is_some()
            || self.move_anchor.is_some()
            || self.carried.is_some()
            || self.ruler_anchor.is_some()
            || self.stretching().is_some()
            || self.area_drag.is_some()
    }

    pub fn follows_pointer(&self) -> bool {
        self.is_placing() || self.current_tool == Tool::Ruler
    }

    fn placement(&self, cx: &App) -> Option<Placement> {
        if let Some(drag) = self.stretching() {
            let Grip { index, side } = drag.grip;
            let Element::Boundary(boundary) = self.get_cell(cx).elements.get(index)? else {
                return None;
            };
            return Some(Placement::Stretch {
                boundary: boundary.clone(),
                side,
                position: drag.position(grid::snap_step(self.db_unit(cx)))?,
            });
        }
        if let Some(anchor) = self.move_anchor {
            return Some(Placement::Move(Carried {
                elements: self.selected_elements(cx),
                anchor,
            }));
        }
        if let Some(carried) = &self.carried {
            return Some(Placement::Move(carried.clone()));
        }
        let (anchor, layer) = self.draw_anchor.zip(self.active_layer)?;
        Some(Placement::Draw {
            mode: self.draw_mode,
            layer,
            anchor,
        })
    }

    pub fn pending_edit(&self) -> Edit {
        if self.draw_anchor.is_some() {
            Edit::Draw(self.draw_mode)
        } else {
            Edit::Replace(self.lifted().into_iter().collect())
        }
    }

    pub fn preview(&self, cx: &App) -> Option<Preview> {
        Some(Preview {
            placement: self.placement(cx)?,
            viewport: self.viewport.clone(),
            highlighted_layers: self.highlighted_layers.clone(),
            snap_step: grid::snap_step(self.db_unit(cx)),
        })
    }

    pub fn tool(&self) -> Tool {
        self.current_tool
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.finish_label(cx);
        self.current_tool = tool;
        self.hovered = None;
        self.grip = None;
        self.edge_drag = None;
        self.area_drag = None;
        self.move_anchor = None;
        self.carried = None;
        self.draw_anchor = None;
        self.ruler_anchor = None;
        println!("Selecting tool: {:?}", tool);
        cx.notify();
    }

    pub fn draw_mode(&self) -> DrawMode {
        self.draw_mode
    }

    pub fn draw_with(&mut self, mode: DrawMode, cx: &mut Context<Self>) {
        self.draw_mode = mode;
        self.set_tool(Tool::Draw, cx);
    }

    pub(super) fn move_click(
        &mut self,
        cx: &mut Context<Self>,
        clicked: Option<usize>,
        position: gds::Point,
        step: i64,
        shift: bool,
    ) {
        match self.move_anchor.take() {
            None => {
                if shift {
                    self.toggle_selected(clicked);
                } else {
                    let Some(i) = clicked else {
                        self.selected.clear();
                        cx.notify();
                        return;
                    };
                    if !self.selected.contains(&i) {
                        self.selected.clear();
                        self.selected.insert(i);
                    }
                    self.move_anchor = Some(position);
                }
            }
            Some(anchor) => {
                let offset = grid::snap(position - anchor, step);
                self.move_elements(cx, self.selected.iter().copied().collect(), offset);
            }
        }
        cx.notify();
    }

    pub(super) fn draw_click(
        &mut self,
        cx: &mut Context<Self>,
        position: gds::Point,
        step: i64,
        square: bool,
    ) {
        let Some(layer) = self.active_layer else {
            return;
        };
        self.hidden_layers.remove(&layer);
        cx.notify();

        let Some(anchor) = self.draw_anchor else {
            self.draw_anchor = Some(grid::snap(position, step));
            return;
        };
        let corner = opposite_corner(anchor, position, step, square);
        let Some(rectangle) = gds::Boundary::rectangle(layer, anchor, corner) else {
            return;
        };
        self.draw_anchor = None;
        let replacement = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            let replacement = Edit::Draw(self.draw_mode).apply(cell, vec![rectangle])?;
            cx.notify();
            Some(replacement)
        });
        if let Some(replacement) = replacement {
            if !replacement.indices.is_empty() {
                self.selected.clear();
            }
            self.record(Action::Restore(replacement));
        }
    }

    pub fn ruler_snap(&self, cx: &App, position: Point<Pixels>, straight: bool) -> Option<Snap> {
        let viewport = self.viewport.get()?;
        let edges: Vec<gds::Edge> = self
            .expanded
            .edges()
            .iter()
            .filter(|edge| self.is_layer_visible(edge.layer))
            .copied()
            .collect();
        Some(ruler::snap(
            viewport.screen_to_cell(position),
            self.ruler_anchor.filter(|_| straight),
            &edges,
            viewport.scale,
            grid::snap_step(self.db_unit(cx)),
        ))
    }

    pub fn ruler_to(&self, end: gds::Point) -> Option<Ruler> {
        Ruler::new(self.ruler_anchor?, end)
    }

    pub(super) fn ruler_click(
        &mut self,
        cx: &mut Context<Self>,
        position: Point<Pixels>,
        straight: bool,
    ) {
        let Some(snap) = self.ruler_snap(cx, position, straight) else {
            return;
        };
        if self.ruler_anchor.is_none() {
            self.ruler_anchor = Some(snap.point);
        } else if let Some(ruler) = self.ruler_to(snap.point) {
            self.ruler_anchor = None;
            self.change_rulers(self.rulers.iter().copied().chain([ruler]).collect());
        }
        cx.notify();
    }

    pub fn cancel_placement(&mut self, cx: &mut Context<Self>) {
        if self.cancel_label(cx) {
            return;
        }
        if self.cancel_edge_drag().is_some() || self.cancel_area_drag() {
            cx.notify();
            return;
        }
        let moving = self.move_anchor.take().is_some() || self.carried.take().is_some();
        let drawing = self.draw_anchor.take().is_some();
        let measuring = self.ruler_anchor.take().is_some();
        if moving || drawing || measuring {
            cx.notify();
            return;
        }
        if !self.selected.is_empty() {
            self.selected.clear();
        } else if self.focused_violation().is_some() {
            self.focused_violation = None;
        } else if self.focused_transistor().is_some() {
            self.focused_channel = None;
        } else if self.net_seed.is_some() {
            self.net_seed = None;
            self.highlighted_net = None;
        } else if !self.rulers.is_empty() {
            self.change_rulers(vec![]);
        } else {
            return;
        }
        cx.notify();
    }

    pub(super) fn lifted(&self) -> HashSet<usize> {
        if self.move_anchor.is_some() {
            return self.selected.clone();
        }
        self.stretching()
            .map(|drag| drag.grip.index)
            .into_iter()
            .collect()
    }
}
