use gds::Rect;
use gpui_kit::{App, Context, MouseMoveEvent, Pixels, Point, ScrollEvent, px};

use crate::{
    canvas::cell_view::{CellView, mouse::is_drag},
    rendering::viewport::Viewport,
    units::MICRONS_PER_METER,
};

const ZOOM_BUTTON_FACTOR: f32 = 1.25;
const VIOLATION_CONTEXT_MICRONS: f64 = 1.;

impl CellView {
    pub fn zoom_percent(&self) -> f32 {
        self.viewport.get().map_or(100., |vp| vp.zoom_percent())
    }

    pub fn move_around(&mut self, cx: &mut Context<Self>, event: &MouseMoveEvent) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };

        if !self.panning {
            let Some(press) = self.press_position else {
                return;
            };
            if !is_drag(press, event.position) {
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

    pub(super) fn look_at(&self, cx: &App, area: &Rect) {
        let context = VIOLATION_CONTEXT_MICRONS / (self.db_unit(cx) * MICRONS_PER_METER);
        if let Some(mut vp) = self.viewport.get() {
            vp.look_at(self.canvas_bounds.get(), area, context as f32);
            self.viewport.set(Some(vp));
        }
    }

    pub(super) fn focused_area(&self) -> Option<Rect> {
        if let Some((_, violation)) = self.focused_violation().and(self.focused_violation) {
            return Rect::around(violation.region());
        }
        self.focused_transistor()?;
        Rect::around(self.focused_channel.as_ref()?.coordinates.iter().copied())
    }

    pub fn fit_to_screen(&mut self, cx: &mut Context<Self>) {
        self.extents = self.library.read(cx).cell_extents(&self.current_cell);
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

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom_centered(cx, ZOOM_BUTTON_FACTOR);
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom_centered(cx, 1. / ZOOM_BUTTON_FACTOR);
    }

    fn zoom_centered(&mut self, cx: &mut Context<Self>, factor: f32) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };
        vp.zoom_at(self.canvas_bounds.get().center(), factor);
        self.viewport.set(Some(vp));
        cx.notify();
    }

    pub(super) fn start_pan(&mut self, position: Point<Pixels>) {
        self.press_position = Some(position);
        self.start_mouse = Some(position);
        self.panning = true;
    }

    pub fn viewport(&self) -> Option<Viewport> {
        self.viewport.get()
    }

    pub fn canvas_origin(&self) -> Point<Pixels> {
        self.canvas_bounds.get().origin
    }
}
