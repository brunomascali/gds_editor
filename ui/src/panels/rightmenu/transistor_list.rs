use std::sync::Arc;

use gds::{Netlist, Transistor, TransistorKind};
use gpui_kit::{
    App, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window,
    component::{ActiveTheme, tooltip::Tooltip},
    div,
    prelude::FluentBuilder,
    px, relative, rgb, uniform_list,
};

use crate::{canvas::cell_view::CellView, panels::section, theme::colors, units::format_microns};

const ROW_HEIGHT_PX: f32 = 26.;
const NAME_WIDTH_PX: f32 = 46.;
const KIND_WIDTH_PX: f32 = 50.;
const MIN_HEIGHT: f32 = 0.35;

pub struct TransistorList {
    cell_view: Entity<CellView>,
    open: bool,
}

impl TransistorList {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self {
            cell_view,
            open: true,
        }
    }
}

fn columns(name: String, kind: &'static str, width: String, length: String) -> Div {
    div()
        .w_full()
        .px_2()
        .flex()
        .items_center()
        .child(div().flex_shrink_0().w(px(NAME_WIDTH_PX)).child(name))
        .child(div().flex_shrink_0().w(px(KIND_WIDTH_PX)).child(kind))
        .children(
            [width, length].map(|size| div().flex_1().min_w_0().flex().justify_end().child(size)),
        )
}

fn row(
    index: usize,
    netlist: &Netlist,
    cell_view: &Entity<CellView>,
    cx: &App,
) -> Option<Stateful<Div>> {
    let transistor = netlist.transistors.get(index)?;
    let db_unit = cell_view.read(cx).db_unit(cx);
    let focused = cell_view.read(cx).focused_transistor() == Some(index);
    let size = |length: i32| format_microns(length.into(), db_unit);
    let nets: SharedString = nets_text(netlist, transistor).into();
    let cell_view = cell_view.clone();
    let row = columns(
        format!("M{}", index + 1),
        kind_name(transistor.kind),
        size(transistor.width),
        size(transistor.length),
    )
    .id(("transistor", index))
    .h(px(ROW_HEIGHT_PX))
    .rounded(px(4.))
    .cursor_pointer()
    .when(focused, |row| row.bg(rgb(colors::ROW_SELECTED)))
    .when(!focused, |row| {
        row.hover(|row| row.bg(rgb(colors::ROW_HOVER)))
    })
    .on_click(move |_, window, cx| {
        cell_view.update(cx, |view, cx| {
            view.focus_transistor(index, cx);
            view.focus(window, cx);
        })
    })
    .tooltip(move |window, cx| Tooltip::new(nets.clone()).build(window, cx));
    Some(row)
}

fn kind_name(kind: TransistorKind) -> &'static str {
    match kind {
        TransistorKind::Nmos => "NMOS",
        TransistorKind::Pmos => "PMOS",
    }
}

fn nets_text(netlist: &Netlist, transistor: &Transistor) -> String {
    let name = |net: usize| netlist.names.get(net).map_or("?", String::as_str);
    let [first, second] = transistor.ends.map(name);
    format!(
        "Gate {}, between {first} and {second}",
        name(transistor.gate)
    )
}

fn count_text(netlist: &Netlist) -> String {
    let count = |kind| {
        let of_kind = netlist.transistors.iter().filter(|t| t.kind == kind);
        of_kind.count()
    };
    format!(
        "{} N, {} P",
        count(TransistorKind::Nmos),
        count(TransistorKind::Pmos)
    )
}

impl Render for TransistorList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let netlist: Option<Arc<Netlist>> = self.cell_view.read(cx).netlist().cloned();
        let found = netlist
            .as_ref()
            .is_some_and(|netlist| !netlist.transistors.is_empty());

        let content = div()
            .w_full()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .text_color(rgb(colors::SELECTION))
            .child(
                section::header()
                    .child(section::collapsible_title(
                        "Transistors",
                        self.open,
                        cx.listener(|this, _, _, cx| {
                            this.open = !this.open;
                            cx.notify();
                        }),
                        cx,
                    ))
                    .when(found, |header| {
                        header.child(
                            div()
                                .text_color(muted)
                                .text_size(px(12.))
                                .children(netlist.as_deref().map(count_text)),
                        )
                    }),
            );
        if !self.open {
            return content;
        }
        let Some(netlist) = netlist.filter(|_| found) else {
            return content.child(
                div()
                    .px_4()
                    .text_color(muted)
                    .child("Poly crossing active shows up here"),
            );
        };
        let cell_view = self.cell_view.clone();
        content
            .flex_1()
            .min_h(relative(MIN_HEIGHT))
            .child(
                div()
                    .flex_shrink_0()
                    .px_2()
                    .pb_1()
                    .text_color(muted)
                    .text_size(px(12.))
                    .child(columns(
                        "Name".into(),
                        "Type",
                        "W (µm)".into(),
                        "L (µm)".into(),
                    )),
            )
            .child(
                div().flex_1().min_h_0().px_2().pb_2().child(
                    uniform_list(
                        "transistor-list",
                        netlist.transistors.len(),
                        move |range, _, cx| {
                            range
                                .filter_map(|index| row(index, &netlist, &cell_view, cx))
                                .collect()
                        },
                    )
                    .size_full(),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transistor_names_its_nets() {
        let transistor = Transistor {
            kind: TransistorKind::Pmos,
            channel: gds::Boundary::default(),
            width: 6300,
            length: 500,
            gate: 0,
            ends: [2, 1],
        };
        let netlist = Netlist {
            names: ["A1", "ZN", "VDD"].map(String::from).to_vec(),
            shapes: vec![],
            transistors: vec![transistor.clone()],
        };
        assert_eq!(
            nets_text(&netlist, &transistor),
            "Gate A1, between VDD and ZN"
        );
        assert_eq!(count_text(&netlist), "0 N, 1 P");
    }
}
