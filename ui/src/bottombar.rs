use gds::Point;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::ActiveTheme,
    div, px, rgb,
};

use crate::{cell_view::CellView, colors, toolbar::Tool};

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
        let status = status_text(
            cell_view.cursor(),
            cell_view.db_unit(cx),
            cell_view.tool(),
            cell_view.selected_count(),
            cell_view.zoom_percent(),
        );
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
            .px(px(12.))
            .child(status)
    }
}

fn status_text(
    cursor: Option<Point>,
    db_unit: f64,
    tool: Tool,
    selected: usize,
    zoom_percent: f32,
) -> String {
    let position = match cursor {
        Some(p) => format_position(p, db_unit),
        None => "X: - Y: -".to_string(),
    };
    format!("{position} | Tool: {tool:?} | {selected} selected | Zoom {zoom_percent:.0}%")
}

fn format_position(p: Point, db_unit: f64) -> String {
    let microns = db_unit * MICRONS_PER_METER;
    let decimals = (-microns.log10() - 1e-6).ceil().clamp(0., 9.) as usize;
    format!(
        "X: {:.decimals$} µm Y: {:.decimals$} µm",
        p.x as f64 * microns,
        p.y as f64 * microns,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_shows_position_tool_selection_and_zoom() {
        assert_eq!(
            status_text(Some(Point::new(12345, -500)), 1e-10, Tool::Move, 3, 125.),
            "X: 1.2345 µm Y: -0.0500 µm | Tool: Move | 3 selected | Zoom 125%"
        );
    }

    #[test]
    fn position_decimals_follow_database_unit() {
        assert_eq!(
            format_position(Point::new(12345, -500), 1e-9),
            "X: 12.345 µm Y: -0.500 µm"
        );
    }

    #[test]
    fn status_shows_placeholder_without_cursor() {
        assert_eq!(
            status_text(None, 1e-10, Tool::Select, 0, 100.),
            "X: - Y: - | Tool: Select | 0 selected | Zoom 100%"
        );
    }
}
