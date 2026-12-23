use gds::Point;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::ActiveTheme,
    div, px, rgb,
};

use crate::{cell_view::CellView, colors, layers, toolbar::Tool, units::format_length};

pub struct BottomBar {
    cell_view: Entity<CellView>,
}

impl BottomBar {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        let pointer = cell_view.read(cx).pointer().clone();
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        cx.observe(&pointer, |_, _, cx| cx.notify()).detach();
        Self { cell_view }
    }
}

impl Render for BottomBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let position = position_text(cell_view.pointer().read(cx).position, cell_view.db_unit(cx));
        let status = [
            tool_text(cell_view.tool(), cell_view.active_layer()),
            format!("{} selected", cell_view.selected_count()),
            format!("Zoom {:.0}%", cell_view.zoom_percent()),
        ];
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
            .child(items(position.into_iter().flatten()))
            .child(items(status))
    }
}

fn items(texts: impl IntoIterator<Item = String>) -> impl IntoElement {
    div().flex().items_center().gap(px(20.)).children(texts)
}

fn tool_text(tool: Tool, active_layer: Option<i16>) -> String {
    match (tool, active_layer) {
        (Tool::Draw, None) => "Select a layer to draw on".to_string(),
        (Tool::Draw, Some(layer)) => format!("Tool: Draw on {}", layers::name(layer)),
        _ => format!("Tool: {tool:?}"),
    }
}

fn position_text(cursor: Option<Point>, db_unit: f64) -> Option<[String; 2]> {
    let cursor = cursor?;
    Some([
        format!("X: {}", format_length(cursor.x as f64, db_unit)),
        format!("Y: {}", format_length(cursor.y as f64, db_unit)),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_tool_names_its_layer_or_asks_for_one() {
        assert_eq!(tool_text(Tool::Draw, None), "Select a layer to draw on");
        assert_eq!(tool_text(Tool::Draw, Some(11)), "Tool: Draw on metal1");
        assert_eq!(tool_text(Tool::Select, Some(11)), "Tool: Select");
    }

    #[test]
    fn position_is_shown_in_microns() {
        assert_eq!(
            position_text(Some(Point::new(12345, -500)), 1e-10),
            Some(["X: 1.2345 µm".to_string(), "Y: -0.0500 µm".to_string()])
        );
    }

    #[test]
    fn position_is_left_out_without_a_cursor() {
        assert_eq!(position_text(None, 1e-10), None);
    }
}
