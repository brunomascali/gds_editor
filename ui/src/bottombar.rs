use gds::Point;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::ActiveTheme,
    div, px, rgb,
};

use crate::{cell_view::CellView, colors};

const MICRONS_PER_METER: f64 = 1e6;

pub struct BottomBar {
    cell_view: Entity<CellView>,
}

impl BottomBar {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self { cell_view }
    }
}

impl Render for BottomBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let position = cell_view
            .cursor()
            .map(|p| format_position(p, cell_view.db_unit(cx)))
            .unwrap_or_default();
        let selected = format!("{} selected", cell_view.selected_count());
        let theme = cx.theme();

        div()
            .bg(rgb(colors::BOTTOMBAR))
            .border_t_1()
            .border_color(theme.title_bar_border)
            .text_color(theme.muted_foreground)
            .text_size(px(12.))
            .flex_shrink_0()
            .h(px(24.))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.))
            .child(position)
            .child(selected)
    }
}

fn format_position(p: Point, db_unit: f64) -> String {
    let microns = db_unit * MICRONS_PER_METER;
    let decimals = (-microns.log10() - 1e-6).ceil().clamp(0., 9.) as usize;
    format!(
        "X: {:.decimals$} µm  Y: {:.decimals$} µm",
        p.x as f64 * microns,
        p.y as f64 * microns,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_is_shown_in_microns_at_database_precision() {
        let p = Point::new(12345, -500);
        assert_eq!(format_position(p, 1e-10), "X: 1.2345 µm  Y: -0.0500 µm");
        assert_eq!(format_position(p, 1e-9), "X: 12.345 µm  Y: -0.500 µm");
    }
}
