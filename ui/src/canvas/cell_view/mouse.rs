use gds::Element;
use gpui_kit::{App, ClickEvent, Context, Pixels, Point, Window};

use crate::{
    canvas::cell_view::CellView,
    editing::{
        stretch::{EdgeDrag, Grip},
        tool::Tool,
    },
    rendering::grid,
};

const DRAG_THRESHOLD: f32 = 6.0;

impl CellView {
    pub(super) fn stretching(&self) -> Option<&EdgeDrag> {
        self.edge_drag.as_ref().filter(|drag| drag.started)
    }

    fn grip_at(&self, cx: &App, position: Point<Pixels>) -> Option<Grip> {
        if self.current_tool != Tool::Select || self.is_locked() || self.carried.is_some() {
            return None;
        }
        let viewport = self.viewport.get()?;
        let elements = &self.get_cell(cx).elements;
        let selected = self
            .selected
            .iter()
            .filter_map(|&index| match elements.get(index)? {
                Element::Boundary(boundary) => Some((index, boundary)),
                _ => None,
            });
        Grip::nearest(selected, viewport.screen_to_cell(position), viewport.scale)
    }

    pub(super) fn press(&mut self, cx: &App, position: Point<Pixels>) {
        self.press_position = Some(position);
        self.start_mouse = None;
        self.panning = false;
        self.skip_click = false;
        self.edge_drag = self
            .grip_at(cx, position)
            .zip(self.viewport.get())
            .map(|(grip, vp)| EdgeDrag::new(grip, vp.screen_to_cell(position), position));
    }

    pub(super) fn drag_edge(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let Some((drag, viewport)) = self.edge_drag.as_mut().zip(self.viewport.get()) else {
            return;
        };
        drag.mouse = viewport.screen_to_cell(position);
        if !drag.started && is_drag(drag.press_position, position) {
            drag.started = true;
            self.grip = None;
            self.hovered = None;
            cx.notify();
        }
    }

    pub(super) fn finish_drag(&mut self, cx: &mut Context<Self>, shift: bool) {
        self.finish_edge_drag(cx);
        self.finish_area_drag(cx, shift);
    }

    pub(super) fn cancel_edge_drag(&mut self) -> Option<EdgeDrag> {
        let drag = self.edge_drag.take().filter(|drag| drag.started)?;
        self.cancel_press();
        self.skip_click = true;
        Some(drag)
    }

    fn finish_edge_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.cancel_edge_drag() else {
            return;
        };
        cx.notify();
        let step = grid::snap_step(self.db_unit(cx));
        let Some(position) = drag.position(step) else {
            return;
        };
        let Grip { index, side } = drag.grip;
        self.replace_shapes(cx, |cell| cell.stretch(index, &side, position, step as i32));
    }

    pub fn cancel_press(&mut self) {
        self.press_position = None;
        self.start_mouse = None;
        self.panning = false;
    }

    pub fn handle_click(
        &mut self,
        cx: &mut Context<Self>,
        event: &ClickEvent,
        window: &mut Window,
    ) {
        window.focus(&self.focus_handle, cx);
        if self.label_edit.is_some() {
            self.finish_label(cx);
            return;
        }
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        let position = viewport.screen_to_cell(event.position());
        let step = grid::snap_step(self.db_unit(cx));
        if let Some(carried) = self.carried.take() {
            self.place_carried(cx, carried, position, step);
            return;
        }
        let clicked = self.element_at(cx, event.position());
        match self.current_tool {
            Tool::Move | Tool::Draw | Tool::Label if self.is_locked() => return,
            Tool::Move => {
                self.move_click(cx, clicked, position, step, event.modifiers().shift);
                return;
            }
            Tool::Label => {
                self.label_click(cx, event.position(), position, step);
                return;
            }
            Tool::Draw => {
                self.draw_click(cx, position, step, event.modifiers().shift);
                return;
            }
            Tool::Ruler => {
                self.ruler_click(cx, event.position(), event.modifiers().shift);
                return;
            }
            Tool::Net => {
                self.net_click(cx, position);
                return;
            }
            Tool::Select => {}
        }
        if event.click_count() == 2
            && let Some(index) = self.label_at(cx, event.position())
        {
            self.edit_label(cx, index);
            return;
        }
        if clicked.is_none() && self.grip_at(cx, event.position()).is_some() {
            return;
        }
        self.grip = None;

        if event.modifiers().shift {
            self.toggle_selected(clicked);
        } else {
            self.selected.clear();
            self.selected.extend(clicked);
        }
        cx.notify();
    }

    pub(super) fn update_cursor(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let position = self.viewport.get().map(|vp| vp.screen_to_cell(position));
        self.set_pointer(position, cx);
    }

    pub(super) fn mouse_left(&mut self, cx: &mut Context<Self>) {
        self.set_pointer(None, cx);
        let had_grip = self.grip.take().is_some();
        if self.hovered.take().is_some() || had_grip {
            cx.notify();
        }
    }

    pub fn update_hover(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        if self.current_tool.places_points() || self.is_placing() {
            return;
        }
        let grip = self.grip_at(cx, position);
        let hovered = self.element_at(cx, position).filter(|_| grip.is_none());
        if hovered != self.hovered || grip != self.grip {
            self.hovered = hovered;
            self.grip = grip;
            cx.notify();
        }
    }
}

pub(super) fn is_drag(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    let moved = to - from;
    moved.x.as_f32().hypot(moved.y.as_f32()) >= DRAG_THRESHOLD
}
