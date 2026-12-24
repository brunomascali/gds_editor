use std::time::Duration;

use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
    component::{ActiveTheme, Sizable, switch::Switch},
    div, px, rgb,
};

use crate::{
    cell_view::CellView,
    colors,
    drc::{DrcStatus, RuleResult},
    visibility_toggle::visibility_toggle,
};

const HIDDEN_OPACITY: f32 = 0.45;

pub struct DrcPanel {
    cell_view: Entity<CellView>,
}

impl DrcPanel {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self { cell_view }
    }

    fn live_row(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let cell_view = self.cell_view.clone();

        div()
            .w_full()
            .h(px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .text_color(rgb(colors::SELECTION))
            .child("Check while editing")
            .child(
                Switch::new("live-drc")
                    .small()
                    .color(rgb(colors::ACCENT))
                    .checked(self.cell_view.read(cx).is_live_drc())
                    .on_change(move |live, _, cx| {
                        cell_view.update(cx, |view, cx| view.set_live_drc(*live, cx))
                    }),
            )
    }

    fn rule_row(
        &self,
        index: usize,
        result: &RuleResult,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let visible = self.cell_view.read(cx).is_rule_visible(&result.name);
        let opacity = if visible { 1. } else { HIDDEN_OPACITY };
        let count = result.violations.len();
        let cell_view = self.cell_view.clone();
        let name = result.name.clone();

        div()
            .w_full()
            .h(px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .opacity(opacity)
                    .text_color(rgb(colors::SELECTION))
                    .child(result.name.clone()),
            )
            .child(
                div()
                    .opacity(opacity)
                    .text_color(rgb(colors::DRC_FAILED))
                    .child(count.to_string()),
            )
            .child(
                visibility_toggle(format!("toggle_rule_visibility_{index}"), visible, cx)
                    .tooltip(if visible {
                        "Hide violations"
                    } else {
                        "Show violations"
                    })
                    .on_click(move |_, _, cx| {
                        cell_view.update(cx, |view, cx| view.toggle_rule(&name, cx))
                    }),
            )
    }
}

impl Render for DrcPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.cell_view.read(cx).drc_status();
        let color = match status {
            DrcStatus::NotRun | DrcStatus::Running | DrcStatus::Outdated => {
                cx.theme().muted_foreground
            }
            DrcStatus::Failed(_) => rgb(colors::DRC_FAILED).into(),
            DrcStatus::Finished { .. } if status.violation_count() > 0 => {
                rgb(colors::DRC_FAILED).into()
            }
            DrcStatus::Finished { .. } if status.has_skipped() => cx.theme().muted_foreground,
            DrcStatus::Finished { .. } => rgb(colors::DRC_PASSED).into(),
        };

        div()
            .id("drc-panel")
            .size_full()
            .overflow_y_scroll()
            .px_4()
            .pb_2()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .child(self.live_row(cx))
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .pb_2()
                    .text_color(color)
                    .child(status_label(status)),
            )
            .children(
                status
                    .results()
                    .iter()
                    .enumerate()
                    .filter(|(_, result)| !result.violations.is_empty())
                    .map(|(index, result)| self.rule_row(index, result, cx)),
            )
    }
}

fn status_label(status: &DrcStatus) -> String {
    let (results, elapsed) = match status {
        DrcStatus::NotRun => return "Not run".to_string(),
        DrcStatus::Running => return "Checking, editing is locked".to_string(),
        DrcStatus::Outdated => return "Layout changed, run DRC again".to_string(),
        DrcStatus::Failed(error) => return error.clone(),
        DrcStatus::Finished { results, .. } if results.is_empty() => {
            return "No rules to check".to_string();
        }
        DrcStatus::Finished { results, elapsed } => (results, *elapsed),
    };
    let outcome = match status.violation_count() {
        0 => "Passed".to_string(),
        count => counted(count, "violation"),
    };
    let mut parts = vec![
        outcome,
        counted(results.len(), "rule"),
        format_duration(elapsed),
    ];
    if status.has_skipped() {
        parts.push("some polygons skipped".to_string());
    }
    parts.join(" · ")
}

fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

fn format_duration(duration: Duration) -> String {
    match duration.as_secs_f64() * 1000. {
        ms if ms < 1. => "<1 ms".to_string(),
        ms if ms < 999.5 => format!("{ms:.0} ms"),
        ms => format!("{:.2} s", ms / 1000.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finished(skipped: usize) -> DrcStatus {
        let result = |name: &str, skipped| RuleResult {
            name: name.into(),
            violations: vec![],
            skipped,
        };
        DrcStatus::Finished {
            results: vec![result("POLY.1", skipped), result("POLY.2", 0)],
            elapsed: Duration::from_millis(38),
        }
    }

    #[test]
    fn labels_describe_the_status() {
        assert_eq!(status_label(&DrcStatus::NotRun), "Not run");
        assert_eq!(
            status_label(&DrcStatus::Running),
            "Checking, editing is locked"
        );
        let no_rules = DrcStatus::Finished {
            results: vec![],
            elapsed: Duration::ZERO,
        };
        assert_eq!(status_label(&no_rules), "No rules to check");
        assert_eq!(status_label(&finished(0)), "Passed · 2 rules · 38 ms");
        assert_eq!(
            status_label(&finished(2)),
            "Passed · 2 rules · 38 ms · some polygons skipped"
        );
    }

    #[test]
    fn counts_are_pluralized() {
        assert_eq!(counted(1, "violation"), "1 violation");
        assert_eq!(counted(12, "violation"), "12 violations");
    }

    #[test]
    fn durations_use_a_fitting_unit() {
        assert_eq!(format_duration(Duration::from_micros(300)), "<1 ms");
        assert_eq!(format_duration(Duration::from_micros(999_700)), "1.00 s");
        assert_eq!(format_duration(Duration::from_millis(1250)), "1.25 s");
    }
}
