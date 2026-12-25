use gds::Point;
use gpui_kit::{
    Context, Div, Entity, IntoElement, ParentElement, Render, Styled, Window,
    component::ActiveTheme, div, px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    drc::DrcStatus,
    editing::tool::{DrawMode, Tool},
    panels::{
        leftmenu::drc_panel::{counted, status_color},
        rightmenu::layer_list::swatch,
    },
    rendering::grid,
    theme::{colors, layers},
    units::format_length,
};

const SWATCH_WIDTH_PX: f32 = 16.;
const SWATCH_HEIGHT_PX: f32 = 11.;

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
        let db_unit = cell_view.db_unit(cx);
        let position = position_text(cell_view.pointer().read(cx).position, db_unit);
        let net = cell_view
            .highlighted_net()
            .map(|(name, _)| format!("Net: {name}"));
        let layer = cell_view.active_layer();
        let tool = tool_text(cell_view.tool(), cell_view.draw_mode(), layer);
        let drc = cell_view.drc_status();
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
            .child(items().children(position.into_iter().flatten()))
            .child(
                items()
                    .children(net)
                    .child(tool)
                    .child(format!("{} selected", cell_view.selected_count()))
                    .child(layer_item(layer))
                    .child(snap_text(db_unit))
                    .child(div().text_color(status_color(drc, cx)).child(drc_text(drc))),
            )
    }
}

fn items() -> Div {
    div().flex().items_center().gap(px(20.))
}

fn layer_item(layer: Option<i16>) -> Div {
    let item = div().flex().items_center().gap(px(6.));
    match layer {
        Some(layer) => item
            .child(swatch(layer).w(px(SWATCH_WIDTH_PX)).h(px(SWATCH_HEIGHT_PX)))
            .child(layers::name(layer)),
        None => item.child("No active layer"),
    }
}

fn tool_text(tool: Tool, draw_mode: DrawMode, active_layer: Option<i16>) -> String {
    match (tool, active_layer) {
        (Tool::Draw, None) => "Select a layer to draw on".to_string(),
        (Tool::Label, None) => "Tool: Label on the polygon you click".to_string(),
        (Tool::Draw, Some(_)) => format!("Tool: {draw_mode:?}"),
        _ => format!("Tool: {tool:?}"),
    }
}

fn snap_text(db_unit: f64) -> String {
    let nanometers = grid::snap_step(db_unit) as f64 * db_unit * 1e9;
    format!("Snap {} nm", (nanometers * 1000.).round() / 1000.)
}

fn drc_text(status: &DrcStatus) -> String {
    match status {
        DrcStatus::NotRun => "DRC not run".to_string(),
        DrcStatus::Running => "DRC running".to_string(),
        DrcStatus::Outdated => "DRC outdated".to_string(),
        DrcStatus::Failed(_) => "DRC failed".to_string(),
        DrcStatus::Finished { results, .. } if results.is_empty() => "No DRC rules".to_string(),
        DrcStatus::Finished { .. } => match status.violation_count() {
            0 => "DRC passed".to_string(),
            count => counted(count, "violation"),
        },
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
    use std::time::Duration;

    use super::*;
    use crate::drc::RuleResult;

    #[test]
    fn draw_tool_asks_for_a_layer_when_there_is_none() {
        let draw = |mode, layer| tool_text(Tool::Draw, mode, layer);
        assert_eq!(draw(DrawMode::Draw, None), "Select a layer to draw on");
        assert_eq!(draw(DrawMode::Merge, Some(11)), "Tool: Merge");
        assert_eq!(
            tool_text(Tool::Select, DrawMode::Draw, Some(11)),
            "Tool: Select"
        );
    }

    #[test]
    fn the_snap_step_is_shown_in_nanometers() {
        assert_eq!(snap_text(1e-10), "Snap 2.5 nm");
        assert_eq!(snap_text(1e-9), "Snap 5 nm");
    }

    #[test]
    fn drc_is_summed_up_in_a_few_words() {
        let finished = DrcStatus::Finished {
            results: vec![RuleResult {
                name: "POLY.1".into(),
                description: None,
                violations: vec![],
                skipped: 0,
            }],
            elapsed: Duration::ZERO,
        };
        assert_eq!(drc_text(&DrcStatus::NotRun), "DRC not run");
        assert_eq!(drc_text(&DrcStatus::Failed("No file".into())), "DRC failed");
        assert_eq!(drc_text(&finished), "DRC passed");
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
