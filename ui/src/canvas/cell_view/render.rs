use gpui_kit::{
    ClickEvent, CursorStyle, HoverListenerMode, InteractiveElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, ScrollEvent,
    StatefulInteractiveElement, Styled, canvas, div,
    prelude::{FluentBuilder, IntoElement},
};

use crate::{
    canvas::{cell_view::CellView, zoom_controls::zoom_controls},
    editing::{ruler, tool::Tool},
    rendering::{
        grid, labels,
        painter::{self, Overlay},
        scale_bar,
        viewport::Viewport,
    },
};

impl Render for CellView {
    fn render(
        &mut self,
        _window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::prelude::Context<Self>,
    ) -> impl IntoElement {
        let library = self.library.read(cx);
        let extents = self.extents.clone();
        let cell = self.expanded.cell.clone();
        let viewport = self.viewport.clone();
        let canvas_bounds = self.canvas_bounds.clone();
        let layout_image = self.layout_image.clone();
        let label_areas = self.label_areas.clone();
        let overlay = Overlay {
            selected: self.selected.clone(),
            hovered: self.hovered,
            hidden_layers: self.hidden_layers.clone(),
            highlighted_layers: self.highlighted_layers.clone(),
            lifted: self.lifted(),
            grip: self.grip.map(|grip| grip.side),
            user_unit: library.user_unit,
            show_labels: self.show_labels,
            only_labels: self.highlighted_net.as_ref().map(|net| net.labels.clone()),
        };
        let mut violations = if self.show_violations && self.violations_lit {
            self.drc.visible_violations(&self.hidden_rules)
        } else {
            vec![]
        };
        let focused = self
            .focused_violation()
            .and(self.focused_violation)
            .map(|(_, violation)| violation);
        violations.extend(focused.filter(|focused| !violations.contains(focused)));
        let focused_area = self.focused_area();
        let net = self.highlighted_net.as_ref().map(|net| net.shapes.clone());
        let db_unit = library.db_unit;
        let snap_step = grid::snap_step(db_unit);
        let rulers = self.rulers.clone();
        let grip = self.stretching().map(|drag| drag.grip).or(self.grip);

        div()
            .id("cell-view")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .when(self.tool().places_points(), |view| {
                view.cursor(CursorStyle::Crosshair)
            })
            .when_some(grip, |view, grip| view.cursor(grip.cursor()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    this.press(cx, event.position)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.finish_drag(cx, event.modifiers.shift)
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.finish_drag(cx, event.modifiers.shift)
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, event: &MouseDownEvent, _window, _cx| {
                    this.start_pan(event.position)
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _, _window, _cx| this.cancel_press()),
            )
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                this.finish_drag(cx, event.modifiers().shift);
                if std::mem::take(&mut this.skip_click) || std::mem::take(&mut this.panning) {
                    return;
                }
                this.handle_click(cx, event, window)
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                if event.dragging() && this.edge_drag.is_some() {
                    this.drag_edge(cx, event.position);
                } else if event.dragging()
                    && this.tool() == Tool::Select
                    && this.carried.is_none()
                    && !this.panning
                {
                    this.drag_area(cx, event.position);
                } else if event.dragging() || event.pressed_button == Some(MouseButton::Middle) {
                    this.move_around(cx, event);
                } else {
                    this.finish_drag(cx, event.modifiers.shift);
                    this.update_hover(cx, event.position);
                }
                this.update_cursor(cx, event.position);
            }))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, inside: &bool, _window, cx| {
                if !inside {
                    this.mouse_left(cx);
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| this.zoom(cx, event)))
            .on_modifiers_changed(cx.listener(|this, _, _window, cx| {
                if this.is_placing() {
                    this.pointer.update(cx, |_, cx| cx.notify());
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let modifiers = event.keystroke.modifiers;
                match event.keystroke.key.as_str() {
                    "z" if modifiers.control && modifiers.shift => this.redo(cx),
                    "z" if modifiers.control => this.undo(cx),
                    "y" if modifiers.control => this.redo(cx),
                    "c" if modifiers.control => this.copy_to_clipboard(cx),
                    "v" if modifiers.control => this.paste(cx),
                    "delete" => this.delete_polygon(cx),
                    "f" => this.fit_to_screen(cx),
                    "v" => this.toggle_violations(cx),
                    "escape" => this.cancel_placement(cx),
                    key => match Tool::for_key(key).filter(|_| !modifiers.modified()) {
                        Some(tool) if tool.edits() && this.is_locked() => {}
                        Some(tool) => this.set_tool(tool, cx),
                        None => println!("key: {key}"),
                    },
                }
            }))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, cx| {
                        canvas_bounds.set(bounds);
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

                        layout_image
                            .borrow_mut()
                            .paint(window, bounds, &vp, &cell, &overlay, snap_step);
                        if let Some(net) = &net {
                            painter::paint_net(window, bounds, &vp, net);
                        }
                        painter::paint_marks(window, &vp, &cell.elements, &overlay);
                        painter::paint_violations(window, &vp, &violations);
                        if let Some(area) = &focused_area {
                            painter::paint_focus(window, &vp, area);
                        }
                        *label_areas.borrow_mut() =
                            labels::paint(window, cx, bounds, &vp, &cell.elements, &overlay);
                        ruler::paint(window, cx, bounds, &vp, &rulers, db_unit);
                        scale_bar::paint(window, cx, bounds, &vp, db_unit);
                    },
                )
                .size_full(),
            )
            .child(zoom_controls(self.labels_visible(), cx))
    }
}
