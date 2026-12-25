pub mod cell_selector;
pub mod drc_panel;
pub mod properties;

use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    assets::IconName,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        separator::Separator,
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    panels::{
        leftmenu::{cell_selector::CellSelector, drc_panel::DrcPanel, properties::Properties},
        section,
    },
    theme::colors,
};

pub struct LeftMenu {
    cell_view: Entity<CellView>,
    cell_selector: Entity<CellSelector>,
    properties: Entity<Properties>,
    drc_panel: Entity<DrcPanel>,
    properties_open: bool,
    drc_open: bool,
}

impl LeftMenu {
    pub fn new(
        cell_view: Entity<CellView>,
        cell_selector: Entity<CellSelector>,
        properties: Entity<Properties>,
        drc_panel: Entity<DrcPanel>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self {
            cell_view,
            cell_selector,
            properties,
            drc_panel,
            properties_open: true,
            drc_open: true,
        }
    }

    fn run_drc_button(&self, cx: &Context<Self>) -> Button {
        let cell_view = self.cell_view.clone();
        let running = cell_view.read(cx).is_locked();

        Button::new("run-drc")
            .primary()
            .cursor_pointer()
            .small()
            .icon(IconName::Play)
            .label(if running { "Running" } else { "Run DRC" })
            .loading(running)
            .tooltip("Check the current cell against the design rules")
            .on_click(move |_, _, cx| cell_view.update(cx, |view, cx| view.run_drc(cx)))
    }
}

impl Render for LeftMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::LEFTMENU))
            .child(section::header().child(section::title("Cell")))
            .child(self.cell_selector.clone())
            .child(divider())
            .child(section::header().child(section::collapsible_title(
                "Properties",
                self.properties_open,
                cx.listener(|this, _, _, cx| {
                    this.properties_open = !this.properties_open;
                    cx.notify();
                }),
                cx,
            )))
            .when(self.properties_open, |menu| {
                menu.child(self.properties.clone())
            })
            .child(divider())
            .child(
                section::header()
                    .child(section::collapsible_title(
                        "DRC",
                        self.drc_open,
                        cx.listener(|this, _, _, cx| {
                            this.drc_open = !this.drc_open;
                            cx.notify();
                        }),
                        cx,
                    ))
                    .child(self.run_drc_button(cx)),
            )
            .when(self.drc_open, |menu| {
                menu.child(div().flex_1().min_h_0().child(self.drc_panel.clone()))
            })
    }
}

fn divider() -> impl IntoElement {
    div()
        .flex_shrink_0()
        .w_full()
        .pt(px(12.))
        .pb(px(4.))
        .child(Separator::horizontal().color(rgb(colors::BORDER)))
}
