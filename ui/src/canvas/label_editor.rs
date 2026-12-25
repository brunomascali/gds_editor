use gds::Point;
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, Styled, Window,
    component::{
        Sizable,
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{canvas::cell_view::CellView, theme::colors};

const WIDTH_PX: f32 = 140.;
const HEIGHT_PX: f32 = 28.;

pub struct LabelEdit {
    pub target: Option<usize>,
    pub layer: i16,
    pub position: Point,
    pub text: String,
}

pub struct LabelEditor {
    cell_view: Entity<CellView>,
    input: Entity<InputState>,
    editing: Option<(Option<usize>, Point)>,
}

impl LabelEditor {
    pub fn new(cell_view: Entity<CellView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Label"));
        cx.observe_in(&cell_view, window, |this, _, window, cx| {
            this.sync(window, cx);
            cx.notify();
        })
        .detach();
        cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            if this.editing.is_none() {
                return;
            }
            let text = input.read(cx).value();
            this.cell_view.update(cx, |view, cx| match event {
                InputEvent::Change => view.type_label(&text),
                InputEvent::PressEnter { .. } => {
                    view.finish_label(cx);
                    view.focus(window, cx);
                }
                InputEvent::Blur => view.finish_label(cx),
                InputEvent::Focus => {}
            });
        })
        .detach();
        Self {
            cell_view,
            input,
            editing: None,
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let edit = self.cell_view.read(cx).label_edit();
        let editing = edit.map(|edit| (edit.target, edit.position));
        if editing == self.editing {
            return;
        }
        self.editing = editing;
        let Some(text) = edit.map(|edit| edit.text.clone()) else {
            return;
        };
        self.input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }
}

impl Render for LabelEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let position = cell_view
            .label_edit()
            .zip(cell_view.viewport())
            .map(|(edit, vp)| vp.cell_to_screen(edit.position) - cell_view.canvas_origin());

        div()
            .absolute()
            .inset_0()
            .when_some(position, |layer, position| {
                layer.child(
                    div()
                        .id("label-editor")
                        .occlude()
                        .absolute()
                        .left(position.x - px(WIDTH_PX / 2.))
                        .top(position.y - px(HEIGHT_PX / 2.))
                        .w(px(WIDTH_PX))
                        .h(px(HEIGHT_PX))
                        .rounded(px(4.))
                        .bg(rgb(colors::TOOLBAR))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                this.cell_view.update(cx, |view, cx| {
                                    view.cancel_label(cx);
                                    view.focus(window, cx);
                                });
                            }
                        }))
                        .child(Input::new(&self.input).small()),
                )
            })
    }
}
