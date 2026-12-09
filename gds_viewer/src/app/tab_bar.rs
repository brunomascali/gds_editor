//! The tab bar and its tab widget.

use egui::{Id, Sense, Stroke};

use super::{App, fonts::bold_family};

impl App {
    pub(super) fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut action = None;
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO; // tabs touch each other
                for (index, t) in self.tabs.iter().enumerate() {
                    let (label, tooltip) = t.label();
                    let active = index == self.active;
                    if let Some(a) = tab(ui, &label, &tooltip, active, t.id()) {
                        action = Some((index, a));
                    }
                }
            });
        });
        match action {
            Some((index, TabAction::Activate)) => self.active = index,
            Some((index, TabAction::Close)) => self.close_tab(index, ui.ctx()),
            None => {}
        }
    }
}

pub(super) const TAB_BAR_HEIGHT: f32 = 30.0;
const TAB_FONT_SIZE: f32 = 14.5;

enum TabAction {
    Activate,
    Close,
}

/// One tab, full bar height: the whole tab is the click target and is filled
/// when active (or hovered); the × on the right closes it, as does a middle click.
fn tab(ui: &mut egui::Ui, label: &str, tooltip: &str, active: bool, id: Id) -> Option<TabAction> {
    const PAD: f32 = 12.0; // left/right padding
    const GAP: f32 = 8.0; // between text and ×
    const CLOSE: f32 = 16.0; // × button size

    let visuals = ui.visuals().clone();
    let text_color = if active {
        visuals.strong_text_color()
    } else {
        visuals.text_color()
    };
    let family = if active {
        bold_family()
    } else {
        egui::FontFamily::Proportional
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::new(TAB_FONT_SIZE, family),
        text_color,
    );

    let size = egui::vec2(PAD + galley.size().x + GAP + CLOSE + PAD, TAB_BAR_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_text(tooltip);
    // Registered after the tab, so it takes the click when the pointer is on the ×.
    let close_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - PAD - CLOSE / 2.0, rect.center().y),
        egui::vec2(CLOSE, CLOSE),
    );
    let close = ui
        .interact(close_rect, id.with("close tab"), Sense::click())
        .on_hover_text("Close tab");

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
        } else if response.hovered() {
            painter.rect_filled(rect, 0.0, visuals.widgets.hovered.weak_bg_fill);
        }
        // thin divider on the right edge
        painter.vline(
            rect.right() - 0.5,
            rect.y_range(),
            Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
        );

        let text_pos = egui::pos2(rect.left() + PAD, rect.center().y - galley.size().y / 2.0);
        painter.galley(text_pos, galley, text_color);

        if close.hovered() {
            painter.rect_filled(close_rect, 3.0, visuals.widgets.hovered.bg_fill);
        }
        let c = close_rect.center();
        let r = 3.5;
        let stroke = Stroke::new(1.5, text_color);
        painter.line_segment([c + egui::vec2(-r, -r), c + egui::vec2(r, r)], stroke);
        painter.line_segment([c + egui::vec2(-r, r), c + egui::vec2(r, -r)], stroke);
    }

    if close.clicked() || response.middle_clicked() {
        Some(TabAction::Close)
    } else if response.clicked() {
        Some(TabAction::Activate)
    } else {
        None
    }
}
