pub mod cell_selector;
pub mod drc_panel;
pub mod properties;

use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled, Window,
    assets::IconName,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        separator::Separator,
    },
    div, px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    panels::leftmenu::{cell_selector::CellSelector, drc_panel::DrcPanel, properties::Properties},
    theme::colors,
};

pub struct LeftMenu {
    cell_view: Entity<CellView>,
    cell_selector: Entity<CellSelector>,
    properties: Entity<Properties>,
    drc_panel: Entity<DrcPanel>,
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
            .child(section_title("Cell"))
            .child(self.cell_selector.clone())
            .child(divider())
            .child(section_title("Properties"))
            .child(self.properties.clone())
            .child(divider())
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pr_2()
                    .child(section_title("DRC"))
                    .child(self.run_drc_button(cx)),
            )
            .child(div().flex_1().min_h_0().child(self.drc_panel.clone()))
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

fn section_title(title: &'static str) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px_4()
        .py(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors::SELECTION))
        .child(title)
}
