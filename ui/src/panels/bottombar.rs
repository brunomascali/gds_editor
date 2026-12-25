use gds::Point;
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::ActiveTheme,
    div, px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    editing::tool::{DrawMode, Tool},
    theme::{colors, layers},
    units::format_length,
};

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
            cell_view
                .highlighted_net()
                .map(|(name, _)| format!("Net: {name}"))
                .unwrap_or_default(),
            tool_text(
                cell_view.tool(),
                cell_view.draw_mode(),
                cell_view.active_layer(),
            ),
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
    div()
        .flex()
        .items_center()
        .gap(px(20.))
        .children(texts.into_iter().filter(|text| !text.is_empty()))
}

fn tool_text(tool: Tool, draw_mode: DrawMode, active_layer: Option<i16>) -> String {
    let layer = match (tool, active_layer) {
        (Tool::Draw, None) => return "Select a layer to draw on".to_string(),
        (Tool::Label, None) => return "Tool: Label on the polygon you click".to_string(),
        (Tool::Label, Some(layer)) => return format!("Tool: Label on {}", layers::name(layer)),
        (Tool::Draw, Some(layer)) => layer,
        _ => return format!("Tool: {tool:?}"),
    };
    let preposition = match draw_mode {
        DrawMode::Draw => "on",
        DrawMode::Merge => "into",
        DrawMode::Erase => "from",
    };
    format!("Tool: {draw_mode:?} {preposition} {}", layers::name(layer))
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
        let draw = |mode, layer| tool_text(Tool::Draw, mode, layer);
        assert_eq!(draw(DrawMode::Draw, None), "Select a layer to draw on");
        assert_eq!(draw(DrawMode::Draw, Some(11)), "Tool: Draw on metal1");
        assert_eq!(draw(DrawMode::Merge, Some(11)), "Tool: Merge into metal1");
        assert_eq!(draw(DrawMode::Erase, Some(11)), "Tool: Erase from metal1");
        assert_eq!(
            tool_text(Tool::Select, DrawMode::Draw, Some(11)),
            "Tool: Select"
        );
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
