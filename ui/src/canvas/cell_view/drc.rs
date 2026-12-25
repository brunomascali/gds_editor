use std::time::Duration;

use gds::Rect;
use gpui_kit::{AppContext, Context, Task};

use crate::{
    canvas::cell_view::CellView,
    drc::{DrcStatus, RULES_PATH},
};

const BLINK_INTERVAL: Duration = Duration::from_millis(500);

impl CellView {
    pub fn run_drc(&mut self, cx: &mut Context<Self>) {
        let db_unit = self.db_unit(cx);
        let cell = self.expanded.cell.clone();
        self.stop_editing();
        self.drc = DrcStatus::Running;
        self.finish_drc(
            cx.background_spawn(async move { DrcStatus::run(&cell, RULES_PATH, db_unit) }),
            cx,
        );
        cx.notify();
    }

    pub fn is_locked(&self) -> bool {
        self.drc == DrcStatus::Running
    }

    fn stop_editing(&mut self) {
        self.label_edit = None;
        self.cancel_edge_drag();
        self.edge_drag = None;
        self.move_anchor = None;
        self.carried = None;
        self.draw_anchor = None;
        self.grip = None;
    }

    pub(super) fn refresh_drc(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.drc,
            DrcStatus::NotRun | DrcStatus::Running | DrcStatus::Failed(_)
        ) {
            return;
        }
        let cell = self.expanded.cell.clone();
        let db_unit = self.db_unit(cx);
        self.finish_drc(
            cx.background_spawn(async move { DrcStatus::refresh(&cell, RULES_PATH, db_unit) }),
            cx,
        );
    }

    fn finish_drc(&mut self, check: Task<DrcStatus>, cx: &mut Context<Self>) {
        self.refresh = Some(cx.spawn(async move |this, cx| {
            let status = check.await;
            let _ = this.update(cx, |this, cx| {
                this.drc = status;
                this.start_blinking(cx);
                cx.notify();
            });
        }));
    }

    pub fn is_live_drc(&self) -> bool {
        self.live_drc
    }

    pub fn set_live_drc(&mut self, live: bool, cx: &mut Context<Self>) {
        self.live_drc = live;
        if live && self.drc == DrcStatus::Outdated {
            self.refresh_drc(cx);
        }
        cx.notify();
    }

    fn start_blinking(&mut self, cx: &mut Context<Self>) {
        self.violations_lit = true;
        self.blink = (self.drc.violation_count() > 0).then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BLINK_INTERVAL).await;
                    let blinking = this.update(cx, |view, cx| view.blink(cx));
                    if !blinking.unwrap_or(false) {
                        break;
                    }
                }
            })
        });
    }

    fn blink(&mut self, cx: &mut Context<Self>) -> bool {
        if self.drc.violation_count() == 0 {
            return false;
        }
        self.violations_lit = !self.violations_lit;
        if self.show_violations && self.drc.has_visible_violations(&self.hidden_rules) {
            cx.notify();
        }
        true
    }

    pub fn drc_status(&self) -> &DrcStatus {
        &self.drc
    }

    pub fn focused_violation(&self) -> Option<(usize, usize)> {
        let (rule, relation) = self.focused_violation.as_ref()?;
        let violations = &self.drc.results().get(*rule)?.violations;
        let index = violations.iter().position(|other| other == relation)?;
        Some((*rule, index))
    }

    pub fn focus_violation(&mut self, rule: usize, index: usize, cx: &mut Context<Self>) {
        let violation = self
            .drc
            .results()
            .get(rule)
            .and_then(|result| result.violations.get(index).copied());
        let Some(violation) = violation else {
            return;
        };
        self.focused_violation = Some((rule, violation));
        self.focused_channel = None;
        if let Some(area) = Rect::around(violation.region()) {
            self.look_at(cx, &area);
        }
        cx.notify();
    }

    pub fn violations_visible(&self) -> bool {
        self.show_violations
    }

    pub fn toggle_violations(&mut self, cx: &mut Context<Self>) {
        self.show_violations = !self.show_violations;
        self.violations_lit = true;
        cx.notify();
    }

    pub fn is_rule_visible(&self, name: &str) -> bool {
        !self.hidden_rules.contains(name)
    }

    pub fn toggle_rule(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self.hidden_rules.remove(name) {
            self.hidden_rules.insert(name.to_string());
        }
        cx.notify();
    }
}
