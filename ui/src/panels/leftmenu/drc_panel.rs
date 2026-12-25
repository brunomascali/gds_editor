use std::{collections::HashSet, time::Duration};

use gds::EdgeRelation;
use gpui_kit::{
    App, AppContext, Context, Entity, Hsla, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
    assets::IconName,
    component::{
        ActiveTheme, Icon, Sizable,
        checkbox::Checkbox,
        list::ListItem,
        tooltip::Tooltip,
        tree::{TreeEntry, TreeEvent, TreeItem, TreeState, tree},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    drc::{DrcStatus, RuleResult},
    panels::visibility_toggle::visibility_toggle,
    theme::colors,
    units::{MICRONS_PER_METER, format_length},
};

const HIDDEN_OPACITY: f32 = 0.45;
const ROW_HEIGHT_PX: f32 = 28.;
const TOOLTIP_WIDTH_PX: f32 = 280.;

pub struct DrcPanel {
    cell_view: Entity<CellView>,
    tree: Entity<TreeState>,
    results: Vec<RuleResult>,
    open_rules: HashSet<SharedString>,
    focused: Option<SharedString>,
}

impl DrcPanel {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        cx.observe(&cell_view, |this, _, cx| {
            this.update_tree(cx);
            cx.notify();
        })
        .detach();
        cx.observe(&tree, |this, _, cx| this.follow_selection(cx))
            .detach();
        cx.subscribe(&tree, |this, _, event, _| {
            match event {
                TreeEvent::Expanded(id) => this.open_rules.insert(id.clone()),
                TreeEvent::Collapsed(id) => this.open_rules.remove(id),
            };
        })
        .detach();
        Self {
            cell_view,
            tree,
            results: vec![],
            open_rules: HashSet::new(),
            focused: None,
        }
    }

    fn checkbox_row(
        &self,
        id: &'static str,
        label: &'static str,
        checked: bool,
        on_change: fn(&mut CellView, bool, &mut Context<CellView>),
    ) -> impl IntoElement + use<> {
        let cell_view = self.cell_view.clone();

        div()
            .w_full()
            .h(px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .child(
                Checkbox::new(id)
                    .small()
                    .label(label)
                    .text_size(px(13.))
                    .cursor_pointer()
                    .checked(checked)
                    .on_change(move |on, _, cx| {
                        cell_view.update(cx, |view, cx| on_change(view, *on, cx))
                    }),
            )
    }

    fn update_tree(&mut self, cx: &mut Context<Self>) {
        let cell_view = self.cell_view.read(cx);
        let results = cell_view.drc_status().results();
        let focused = cell_view
            .focused_violation()
            .map(|(rule, index)| violation_id(rule, index));

        let changed = (self.results != results).then(|| results.to_vec());
        let items = changed
            .is_some()
            .then(|| tree_items(results, &self.open_rules));
        if let Some(results) = changed {
            self.results = results;
        } else if focused == self.focused {
            return;
        }
        self.focused = focused.clone();
        self.tree.update(cx, |tree, cx| {
            if let Some(items) = items {
                tree.set_items(items, cx);
            }
            let index = focused.and_then(|id| tree.index_of(&id));
            tree.set_selected_index(index, cx);
        });
    }

    fn follow_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.tree.read(cx).selected_item();
        let Some(id) = selected.map(|item| item.id.clone()) else {
            return;
        };
        if let Row::Violation(rule, index) = Row::parse(&id)
            && self.focused.as_ref() != Some(&id)
        {
            self.focused = Some(id);
            self.cell_view
                .update(cx, |view, cx| view.focus_violation(rule, index, cx));
        }
    }
}

enum Row {
    Rule(usize),
    Violation(usize, usize),
}

impl Row {
    fn parse(id: &str) -> Self {
        let number = |text: &str| text.parse().unwrap_or(usize::MAX);
        match id.split_once('/') {
            Some((rule, index)) => Self::Violation(number(rule), number(index)),
            None => Self::Rule(number(id)),
        }
    }
}

fn violation_id(rule: usize, index: usize) -> SharedString {
    format!("{rule}/{index}").into()
}

fn tree_items(results: &[RuleResult], open: &HashSet<SharedString>) -> Vec<TreeItem> {
    results
        .iter()
        .enumerate()
        .filter(|(_, result)| !result.violations.is_empty())
        .map(|(rule, result)| {
            let id = SharedString::from(rule.to_string());
            let expanded = open.contains(&id);
            let violations = (0..result.violations.len()).map(|index| {
                let label = format!("{} violation {}", result.name, index + 1);
                TreeItem::new(violation_id(rule, index), label)
            });
            TreeItem::new(id, result.name.clone())
                .children(violations)
                .expanded(expanded)
        })
        .collect()
}

fn tree_row(
    index: usize,
    entry: &TreeEntry,
    cell_view: &Entity<CellView>,
    cx: &App,
) -> Option<ListItem> {
    let row = ListItem::new(index)
        .h(px(ROW_HEIGHT_PX))
        .px_2()
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(13.));
    let view = cell_view.read(cx);
    let results = view.drc_status().results();
    match Row::parse(&entry.item().id) {
        Row::Rule(rule) => {
            let result = results.get(rule)?;
            Some(row.child(rule_row(rule, result, entry.is_expanded(), cell_view, cx)))
        }
        Row::Violation(rule, index) => {
            let violation = results.get(rule)?.violations.get(index)?;
            let cell_view = cell_view.clone();
            Some(
                row.child(violation_row(violation, view.db_unit(cx), cx))
                    .on_click(move |_, _, cx| {
                        cell_view.update(cx, |view, cx| view.focus_violation(rule, index, cx))
                    }),
            )
        }
    }
}

fn rule_row(
    rule: usize,
    result: &RuleResult,
    expanded: bool,
    cell_view: &Entity<CellView>,
    cx: &App,
) -> impl IntoElement + use<> {
    let visible = cell_view.read(cx).is_rule_visible(&result.name);
    let opacity = if visible && cell_view.read(cx).violations_visible() {
        1.
    } else {
        HIDDEN_OPACITY
    };
    let cell_view = cell_view.clone();
    let name = result.name.clone();
    let chevron = if expanded {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };

    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .id(format!("rule_{rule}"))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap_2()
                .when_some(result.description.clone(), |label, description| {
                    label.tooltip(move |window, cx| {
                        Tooltip::new(description.clone())
                            .max_w(px(TOOLTIP_WIDTH_PX))
                            .build(window, cx)
                    })
                })
                .child(
                    Icon::new(chevron)
                        .xsmall()
                        .flex_shrink_0()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .opacity(opacity)
                        .child(result.name.clone()),
                )
                .child(
                    div()
                        .opacity(opacity)
                        .text_color(rgb(colors::DRC_FAILED))
                        .child(result.violations.len().to_string()),
                ),
        )
        .child(
            visibility_toggle(format!("toggle_rule_visibility_{rule}"), visible, cx)
                .tooltip(if visible {
                    "Hide violations"
                } else {
                    "Show violations"
                })
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    cell_view.update(cx, |view, cx| view.toggle_rule(&name, cx))
                }),
        )
}

fn violation_row(violation: &EdgeRelation, db_unit: f64, cx: &App) -> impl IntoElement + use<> {
    let at = violation.first.start;
    let microns = |length: i32| f64::from(length) * db_unit * MICRONS_PER_METER;

    div()
        .w_full()
        .pl(px(20.))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(format_length(violation.distance.into(), db_unit))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(format!("{:.2}, {:.2}", microns(at.x), microns(at.y))),
        )
}

impl Render for DrcPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let status = cell_view.drc_status();
        let color = status_color(status, cx);
        let rows = self.cell_view.downgrade();

        div()
            .id("drc-panel")
            .size_full()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .child(
                div()
                    .flex_shrink_0()
                    .px_4()
                    .child(self.checkbox_row(
                        "live-drc",
                        "Check while editing",
                        cell_view.is_live_drc(),
                        |view, live, cx| view.set_live_drc(live, cx),
                    ))
                    .child(self.checkbox_row(
                        "show-violations",
                        "Show violations (V)",
                        cell_view.violations_visible(),
                        |view, _, cx| view.toggle_violations(cx),
                    ))
                    .child(
                        div()
                            .w_full()
                            .pb_2()
                            .text_color(color)
                            .child(status_label(status)),
                    ),
            )
            .child(div().flex_1().min_h_0().px_2().pb_2().child(tree(
                &self.tree,
                move |index, entry, _, _, cx| {
                    rows.upgrade()
                        .and_then(|cell_view| tree_row(index, entry, &cell_view, cx))
                        .unwrap_or_else(|| ListItem::new(index))
                },
            )))
    }
}

pub fn status_color(status: &DrcStatus, cx: &App) -> Hsla {
    match status {
        DrcStatus::NotRun | DrcStatus::Running | DrcStatus::Outdated => cx.theme().muted_foreground,
        DrcStatus::Failed(_) => rgb(colors::DRC_FAILED).into(),
        DrcStatus::Finished { .. } if status.violation_count() > 0 => {
            rgb(colors::DRC_FAILED).into()
        }
        DrcStatus::Finished { .. } if status.has_skipped() => cx.theme().muted_foreground,
        DrcStatus::Finished { .. } => rgb(colors::DRC_PASSED).into(),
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

pub fn counted(count: usize, noun: &str) -> String {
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
            description: None,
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
