use std::collections::BTreeSet;

use gds::{Boundary, Cell, Element, Netlist, Point, Rect, Text};
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, Styled, Window,
    component::{
        ActiveTheme, Sizable,
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    theme::{colors, layers},
    units::{format_area, format_length, format_microns, parse_length},
};

const INPUT_WIDTH_PX: f32 = 124.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Text,
    X,
    Y,
    Width,
    Height,
}

impl Field {
    const ALL: [Self; 5] = [Self::Text, Self::X, Self::Y, Self::Width, Self::Height];
}

#[derive(Debug, PartialEq)]
enum Value {
    Shown(String),
    Typed(Field, String),
}

struct FieldInput {
    field: Field,
    state: Entity<InputState>,
    value: String,
    untouched: SharedString,
}

pub struct Properties {
    cell_view: Entity<CellView>,
    inputs: Vec<FieldInput>,
    subject: Option<(String, usize)>,
}

impl Properties {
    pub fn new(cell_view: Entity<CellView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&cell_view, window, |this, _, window, cx| {
            this.sync(window, cx);
            cx.notify();
        })
        .detach();
        let inputs =
            Field::ALL
                .map(|field| {
                    let state = cx.new(|cx| InputState::new(window, cx));
                    cx.subscribe_in(&state, window, move |this, state, event, window, cx| {
                        match event {
                            InputEvent::Focus => {
                                state.update(cx, |state, cx| state.select_all(window, cx));
                            }
                            InputEvent::PressEnter { .. } => {
                                this.commit(field, window, cx);
                                this.cell_view.read(cx).focus_handle().focus(window, cx);
                            }
                            InputEvent::Blur => this.commit(field, window, cx),
                            InputEvent::Change => {}
                        }
                    })
                    .detach();
                    FieldInput {
                        field,
                        state,
                        value: String::new(),
                        untouched: SharedString::default(),
                    }
                })
                .into();
        Self {
            cell_view,
            inputs,
            subject: None,
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cell_view = self.cell_view.read(cx);
        let db_unit = cell_view.db_unit(cx);
        let selected = cell_view.selected_element(cx);
        let subject = selected.map(|(index, _)| (cell_view.current_cell().to_string(), index));
        let values: Vec<(Field, String)> = selected
            .map(|(_, element)| element_properties(element, db_unit))
            .into_iter()
            .flatten()
            .filter_map(|(_, value)| match value {
                Value::Typed(field, text) => Some((field, text)),
                Value::Shown(_) => None,
            })
            .collect();
        let is_new = subject != self.subject;
        self.subject = subject;
        for (field, value) in values {
            for input in self.inputs.iter_mut().filter(|input| input.field == field) {
                if is_new || input.value != value {
                    input.value = value.clone();
                    set_text(&input.state, &value, window, cx);
                    input.untouched = input.state.read(cx).value();
                }
            }
        }
    }

    fn commit(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.inputs.iter().find(|input| input.field == field) else {
            return;
        };
        let typed = input.state.read(cx).value();
        if self.subject.is_none() || typed == input.untouched {
            return;
        }
        set_text(&input.state, &input.value, window, cx);
        self.cell_view.update(cx, |view, cx| {
            if field == Field::Text {
                return view.rename_selected(&typed, cx);
            }
            let Some(length) = parse_length(&typed, view.db_unit(cx)) else {
                return;
            };
            match field {
                Field::Text => {}
                Field::X => view.set_position(Some(length), None, cx),
                Field::Y => view.set_position(None, Some(length), cx),
                Field::Width => view.set_size(Some(length), None, cx),
                Field::Height => view.set_size(None, Some(length), cx),
            }
        });
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for input in &self.inputs {
            set_text(&input.state, &input.value, window, cx);
        }
        self.cell_view.read(cx).focus_handle().focus(window, cx);
    }

    fn input(&self, field: Field, locked: bool) -> impl IntoElement + use<> {
        let input = self.inputs.iter().find(|input| input.field == field);
        div()
            .flex_shrink_0()
            .w(px(INPUT_WIDTH_PX))
            .children(input.map(|input| {
                Input::new(&input.state)
                    .small()
                    .disabled(locked)
                    .when(field != Field::Text, |input| input.suffix("µm"))
            }))
    }
}

fn set_text(
    state: &Entity<InputState>,
    text: &str,
    window: &mut Window,
    cx: &mut Context<Properties>,
) {
    state.update(cx, |state, cx| {
        state.set_value(text.to_string(), window, cx)
    });
}

impl Render for Properties {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let muted = cx.theme().muted_foreground;
        let content = div()
            .w_full()
            .px_4()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.cancel(window, cx);
                }
            }));

        let db_unit = cell_view.db_unit(cx);
        let locked = cell_view.is_locked();
        let properties = match (cell_view.selected_element(cx), cell_view.selected_count()) {
            (Some((_, element)), _) => element_properties(element, db_unit),
            (None, 0) => {
                let net = cell_view.highlighted_net().zip(cell_view.netlist());
                net.map_or_else(
                    || cell_properties(cell_view.get_cell(cx), cell_view.expanded_cell(), db_unit),
                    |((_, net), netlist)| net_properties(netlist, net),
                )
                .into_iter()
                .map(|(label, value)| (label, Value::Shown(value)))
                .collect()
            }
            (None, _) => {
                return content
                    .text_color(muted)
                    .child(selection_text(&cell_view.selected_elements(cx)));
            }
        };

        content.children(properties.into_iter().map(|(label, value)| {
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().flex_shrink_0().text_color(muted).child(label));
            match value {
                Value::Typed(field, _) => row.child(self.input(field, locked)),
                Value::Shown(value) => row.child(
                    div()
                        .min_w_0()
                        .text_right()
                        .text_color(rgb(colors::SELECTION))
                        .child(value),
                ),
            }
        }))
    }
}

fn selection_text(elements: &[Element]) -> String {
    let labels = elements
        .iter()
        .filter(|element| matches!(element, Element::Text(_)))
        .count();
    let count = |count: usize, name: &str| match count {
        0 => None,
        1 => Some(format!("1 {name}")),
        _ => Some(format!("{count} {name}s")),
    };
    let parts: Vec<String> = [
        count(elements.len() - labels, "polygon"),
        count(labels, "label"),
    ]
    .into_iter()
    .flatten()
    .collect();
    format!("{} selected", parts.join(" and "))
}

fn net_properties(netlist: &Netlist, net: usize) -> Vec<(&'static str, String)> {
    let layers: BTreeSet<i16> = netlist.shapes_of(net).map(|shape| shape.layer).collect();
    let layers: Vec<String> = layers.into_iter().map(layers::name).collect();
    let transistors = &netlist.transistors;
    let gates = transistors.iter().filter(|t| t.gate == net).count();
    let ends = transistors.iter().filter(|t| t.ends.contains(&net)).count();
    vec![
        ("Net", netlist.names[net].clone()),
        ("Shapes", netlist.shapes_of(net).count().to_string()),
        ("Gates", gates.to_string()),
        ("Sources and drains", ends.to_string()),
        ("Layers", layers.join(", ")),
    ]
}

fn cell_properties(cell: &Cell, expanded: &Cell, db_unit: f64) -> Vec<(&'static str, String)> {
    let count = |matches: fn(&Element) -> bool| {
        let count = cell.elements.iter().filter(|e| matches(e)).count();
        count.to_string()
    };
    let mut properties = vec![];
    if let Some((width, height)) = cell_size(expanded) {
        properties.push(("Width", format_length(width, db_unit)));
        properties.push(("Height", format_length(height, db_unit)));
    }
    properties.push(("Polygons", count(|e| matches!(e, Element::Boundary(_)))));
    let cells: usize = cell
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::SRef(sref) => Some(sref.positions().len()),
            _ => None,
        })
        .sum();
    if cells > 0 {
        properties.push(("Cells", cells.to_string()));
    }
    let paths = count(|e| matches!(e, Element::Path(_)));
    if paths != "0" {
        properties.push(("Paths", paths));
    }
    properties.push(("Labels", count(|e| matches!(e, Element::Text(_)))));
    properties.push(("Layers", expanded.layers().len().to_string()));
    properties
}

fn cell_size(cell: &Cell) -> Option<(f64, f64)> {
    let points = || {
        cell.elements.iter().flat_map(|element| match element {
            Element::Boundary(boundary) => boundary.coordinates.as_slice(),
            Element::Path(path) => path.coordinates.as_slice(),
            _ => &[],
        })
    };
    let span = |axis: fn(&Point) -> i32| {
        let min = points().map(axis).min()?;
        let max = points().map(axis).max()?;
        Some(max as f64 - min as f64)
    };
    Some((span(|p| p.x)?, span(|p| p.y)?))
}

fn element_properties(element: &Element, db_unit: f64) -> Vec<(&'static str, Value)> {
    match element {
        Element::Boundary(boundary) => boundary_properties(boundary, db_unit),
        Element::Text(text) => label_properties(text, db_unit),
        Element::Path(_) | Element::SRef(_) => vec![],
    }
}

fn position_properties(origin: Point, db_unit: f64) -> [(&'static str, Value); 2] {
    let microns = |length: i32| format_microns(length.into(), db_unit);
    [
        ("X", Value::Typed(Field::X, microns(origin.x))),
        ("Y", Value::Typed(Field::Y, microns(origin.y))),
    ]
}

fn boundary_properties(boundary: &Boundary, db_unit: f64) -> Vec<(&'static str, Value)> {
    let Rect { min, max } = Rect::around(boundary.coordinates.iter().copied()).unwrap_or_default();
    let resizable = boundary.is_rectangle();
    let size = |field, min: i32, max: i32| {
        let length = f64::from(max) - f64::from(min);
        if resizable {
            Value::Typed(field, format_microns(length, db_unit))
        } else {
            Value::Shown(format_length(length, db_unit))
        }
    };
    let mut properties = vec![("Layer", Value::Shown(layers::name(boundary.layer)))];
    properties.extend(position_properties(min, db_unit));
    properties.extend([
        ("Width", size(Field::Width, min.x, max.x)),
        ("Height", size(Field::Height, min.y, max.y)),
        ("Area", Value::Shown(format_area(boundary.area(), db_unit))),
        (
            "Perimeter",
            Value::Shown(format_length(boundary.perimeter(), db_unit)),
        ),
    ]);
    properties
}

fn label_properties(text: &Text, db_unit: f64) -> Vec<(&'static str, Value)> {
    let mut properties = vec![
        ("Text", Value::Typed(Field::Text, text.text.clone())),
        ("Layer", Value::Shown(layers::name(text.layer))),
    ];
    properties.extend(position_properties(text.position, db_unit));
    properties
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_of_a_cell() {
        let polygon = |layer, (x0, y0), (x1, y1)| {
            Element::Boundary(Boundary {
                layer,
                coordinates: vec![Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1)],
                ..Default::default()
            })
        };
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![
                polygon(9, (1000, 500), (2000, 1500)),
                polygon(11, (1500, 500), (4000, 1000)),
                Element::Text(gds::Text::default()),
            ],
        };
        assert_eq!(
            cell_properties(&cell, &cell, 1e-10),
            [
                ("Width", "0.3000 µm".to_string()),
                ("Height", "0.1000 µm".to_string()),
                ("Polygons", "2".to_string()),
                ("Labels", "1".to_string()),
                ("Layers", "3".to_string()),
            ]
        );
    }

    #[test]
    fn a_chip_counts_its_cells_and_measures_what_is_inside_them() {
        let chip = Cell {
            name: "CHIP".into(),
            elements: vec![
                Element::SRef(gds::SRef::default()),
                Element::SRef(gds::SRef::default()),
            ],
        };
        let expanded = Cell {
            name: "CHIP".into(),
            elements: vec![Element::Boundary(Boundary {
                layer: 9,
                coordinates: vec![Point::new(0, 0), Point::new(1000, 0), Point::new(1000, 500)],
                ..Default::default()
            })],
        };
        assert_eq!(
            cell_properties(&chip, &expanded, 1e-10),
            [
                ("Width", "0.1000 µm".to_string()),
                ("Height", "0.0500 µm".to_string()),
                ("Polygons", "0".to_string()),
                ("Cells", "2".to_string()),
                ("Labels", "0".to_string()),
                ("Layers", "1".to_string()),
            ]
        );
    }

    #[test]
    fn a_net_counts_what_it_connects() {
        let shape = |net, layer| gds::NetShape {
            net,
            boundary: Boundary {
                layer,
                ..Default::default()
            },
        };
        let transistor = |gate, ends| gds::Transistor {
            kind: gds::TransistorKind::Nmos,
            channel: Boundary::default(),
            width: 1,
            length: 1,
            gate,
            ends,
        };
        let netlist = Netlist {
            names: vec!["A".into(), "ZN".into()],
            shapes: vec![shape(1, 11), shape(0, 9), shape(1, 1), shape(1, 11)],
            transistors: vec![transistor(0, [1, 1]), transistor(1, [0, 1])],
        };
        let values: Vec<_> = net_properties(&netlist, 1)
            .into_iter()
            .map(|(_, value)| value)
            .collect();
        assert_eq!(values, ["ZN", "3", "1", "2", "active, metal1"]);
    }

    #[test]
    fn an_empty_cell_has_no_size() {
        assert_eq!(cell_size(&Cell::default()), None);
    }

    #[test]
    fn properties_of_a_contact() {
        let boundary = Boundary {
            layer: 10,
            coordinates: vec![
                Point::new(100, -250),
                Point::new(750, -250),
                Point::new(750, 400),
                Point::new(100, 400),
            ],
            ..Default::default()
        };
        let shown = |text: &str| Value::Shown(text.into());
        let typed = |field, text: &str| Value::Typed(field, text.into());
        assert_eq!(
            boundary_properties(&boundary, 1e-10),
            [
                ("Layer", shown(&layers::name(10))),
                ("X", typed(Field::X, "0.0100")),
                ("Y", typed(Field::Y, "-0.0250")),
                ("Width", typed(Field::Width, "0.0650")),
                ("Height", typed(Field::Height, "0.0650")),
                ("Area", shown("0.004225 µm²")),
                ("Perimeter", shown("0.2600 µm")),
            ]
        );
    }

    #[test]
    fn only_rectangles_can_be_given_a_size() {
        let triangle = Boundary {
            coordinates: vec![Point::new(0, 0), Point::new(500, 0), Point::new(0, 250)],
            ..Default::default()
        };
        let properties = boundary_properties(&triangle, 1e-10);
        assert_eq!(properties[3], ("Width", Value::Shown("0.0500 µm".into())));
        assert_eq!(properties[4], ("Height", Value::Shown("0.0250 µm".into())));
    }

    #[test]
    fn the_selection_names_what_is_in_it() {
        let polygon = Element::from(Boundary::default());
        let label = Element::from(Text::default());
        let text = |elements: &[&Element]| {
            let elements: Vec<Element> = elements.iter().copied().cloned().collect();
            selection_text(&elements)
        };
        assert_eq!(text(&[&polygon, &polygon]), "2 polygons selected");
        assert_eq!(text(&[&label, &label]), "2 labels selected");
        assert_eq!(
            text(&[&polygon, &label, &polygon]),
            "2 polygons and 1 label selected"
        );
    }
}
