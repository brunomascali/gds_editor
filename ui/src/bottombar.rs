use gds::Point;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::ActiveTheme,
    div, px, rgb,
};

use crate::{cell_view::CellView, colors, toolbar::Tool, units::format_length};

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
        Some(p) => format!(
            "X: {} Y: {}",
            format_length(p.x as f64, db_unit),
            format_length(p.y as f64, db_unit),
        ),
        None => "X: - Y: -".to_string(),
    };
    format!("{position} | Tool: {tool:?} | {selected} selected | Zoom {zoom_percent:.0}%")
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
    fn status_shows_placeholder_without_cursor() {
        assert_eq!(
            status_text(None, 1e-10, Tool::Select, 0, 100.),
            "X: - Y: - | Tool: Select | 0 selected | Zoom 100%"
        );
    }
}
