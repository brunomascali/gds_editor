//! Start screen, shown when no file is open or in an empty tab.

use std::{path::PathBuf, sync::Arc};

use egui::{Color32, Sense};

use super::{paths::display_name, recent::RecentFiles};

/// What the start screen asked for.
pub(super) enum StartAction {
    Open,
    OpenRecent(PathBuf),
}

/// Start screen shown when no file is open, centered in the window:
///
/// ```text
/// GET STARTED
/// +  Open File ……………… ctrl-o
///
/// RECENT
///    AND2_X1.gds ……… testdata
/// ```
///
/// Each row is a full-width click target that lights up on hover. Only recent
/// files that still exist are listed here (at most `MAX_RECENT_SHOWN`).
pub(super) fn get_started(ui: &mut egui::Ui, shortcut: &str, recent: &RecentFiles) -> Option<StartAction> {
    const WIDTH: f32 = 280.0;
    const ROW_HEIGHT: f32 = 34.0;
    const GAP: f32 = 10.0; // heading → rows
    const SECTION_GAP: f32 = 24.0; // between sections
    const MAX_RECENT_SHOWN: usize = 5;

    let recent: Vec<&PathBuf> = recent
        .paths()
        .iter()
        .filter(|p| p.exists())
        .take(MAX_RECENT_SHOWN)
        .collect();

    let painter = ui.painter().clone();
    let get_started = section_heading(&painter, "GET STARTED");
    let recent_heading = section_heading(&painter, "RECENT");

    let area = ui.available_rect_before_wrap();
    let width = WIDTH.min(area.width() - 32.0).max(200.0);
    let mut height = get_started.size().y + GAP + ROW_HEIGHT;
    if !recent.is_empty() {
        height += SECTION_GAP + recent_heading.size().y + GAP + ROW_HEIGHT * recent.len() as f32;
    }
    let block = egui::Rect::from_center_size(area.center(), egui::vec2(width, height));

    let mut y = block.top();
    let mut action = None;

    painter.galley(egui::pos2(block.left() + START_INSET, y), get_started.clone(), Color32::PLACEHOLDER);
    y += get_started.size().y + GAP;
    let row = egui::Rect::from_min_size(egui::pos2(block.left(), y), egui::vec2(width, ROW_HEIGHT));
    if start_row(ui, &painter, row, "open", Some("+"), "Open File", shortcut).clicked() {
        action = Some(StartAction::Open);
    }
    y += ROW_HEIGHT;

    if !recent.is_empty() {
        y += SECTION_GAP;
        painter.galley(egui::pos2(block.left() + START_INSET, y), recent_heading.clone(), Color32::PLACEHOLDER);
        y += recent_heading.size().y + GAP;
        for path in recent {
            let row = egui::Rect::from_min_size(egui::pos2(block.left(), y), egui::vec2(width, ROW_HEIGHT));
            // The parent folder's name, so same-named files can be told apart.
            let folder = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let response = start_row(ui, &painter, row, path, None, &display_name(path), &folder)
                .on_hover_text(path.display().to_string());
            if response.clicked() {
                action = Some(StartAction::OpenRecent(path.clone()));
            }
            y += ROW_HEIGHT;
        }
    }

    action
}

const START_INSET: f32 = 10.0; // start-screen row padding; headings line up with it
const START_HEADING: Color32 = Color32::from_rgb(120, 140, 162);
const START_MUTED: Color32 = Color32::from_gray(135);
const START_TEXT: Color32 = Color32::from_gray(228);

/// Small, letter-spaced, uppercase monospace heading.
fn section_heading(painter: &egui::Painter, text: &str) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: egui::FontId::monospace(11.5),
            color: START_HEADING,
            extra_letter_spacing: 0.6,
            ..Default::default()
        },
    );
    painter.layout_job(job)
}

/// Single-line text cut to `max_width` with an ellipsis.
fn elided(painter: &egui::Painter, text: &str, font: egui::FontId, color: Color32, max_width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat { font_id: font, color, ..Default::default() },
    );
    job.wrap = egui::text::TextWrapping {
        max_width,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

/// One start-screen row: optional icon, label, and muted text on the right.
/// The label gets the space the right-hand text doesn't need; both are cut
/// with an ellipsis if they don't fit.
fn start_row(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    row: egui::Rect,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    icon: Option<&str>,
    label: &str,
    right: &str,
) -> egui::Response {
    let response = ui
        .interact(row, ui.scope_id().with(("start row", id_salt)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() {
        painter.rect_filled(row, 4.0, Color32::from_white_alpha(12));
    }

    let y = row.center().y;
    if let Some(icon) = icon {
        painter.text(
            egui::pos2(row.left() + START_INSET, y),
            egui::Align2::LEFT_CENTER,
            icon,
            egui::FontId::proportional(18.0),
            START_MUTED,
        );
    }
    let label_left = row.left() + START_INSET + 24.0;
    let inner_right = row.right() - START_INSET;

    let right = elided(painter, right, egui::FontId::monospace(12.5), START_MUTED, (inner_right - label_left) * 0.45);
    let right_left = inner_right - right.size().x;
    painter.galley(
        egui::pos2(right_left, y - right.size().y / 2.0),
        right,
        START_MUTED,
    );

    let label = elided(painter, label, egui::FontId::proportional(15.0), START_TEXT, right_left - label_left - 12.0);
    painter.galley(egui::pos2(label_left, y - label.size().y / 2.0), label, START_TEXT);

    response
}
