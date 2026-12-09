//! The menu bar.

use std::path::PathBuf;

use super::{
    App,
    paths::display_name,
    shortcuts::{CLOSE_ALL_SHORTCUT, CLOSE_SHORTCUT, NEW_TAB_SHORTCUT, OPEN_SHORTCUT},
};

impl App {
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        // Applied after the menu closure, which borrows self.
        let mut open_recent: Option<PathBuf> = None;
        let mut clear_recent = false;
        let mut reset_colors = false;
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let new_tab = egui::Button::new("New tab")
                    .shortcut_text(ui.ctx().format_shortcut(&NEW_TAB_SHORTCUT));
                if ui.add(new_tab).clicked() {
                    self.new_tab();
                }
                let open = egui::Button::new("Open…").shortcut_text(ui.ctx().format_shortcut(&OPEN_SHORTCUT));
                if ui.add(open).clicked() {
                    self.file_dialog.pick_multiple();
                }
                ui.menu_button("Open Recent", |ui| {
                    if self.recent.paths().is_empty() {
                        ui.add_enabled(false, egui::Button::new("No recent files"));
                    }
                    for path in self.recent.paths() {
                        // Files that no longer exist stay listed, greyed out.
                        let exists = path.exists();
                        let full = path.display().to_string();
                        let item = ui
                            .add_enabled(exists, egui::Button::new(display_name(path)))
                            .on_hover_text(&full)
                            .on_disabled_hover_text(format!("{full}\n(file not found)"));
                        if item.clicked() {
                            open_recent = Some(path.clone());
                        }
                    }
                    ui.separator();
                    let clear = egui::Button::new("Clear Recent Files");
                    if ui.add_enabled(!self.recent.paths().is_empty(), clear).clicked() {
                        clear_recent = true;
                    }
                });
                ui.separator();
                if ui.button("Load layer colors (.lyp)…").clicked() {
                    self.lyp_dialog.pick_file();
                }
                let reset = ui
                    .add_enabled(self.palette.is_some(), egui::Button::new("Reset layer colors"))
                    .on_hover_text("Back to the built-in colors");
                if reset.clicked() {
                    reset_colors = true;
                }
                let close = egui::Button::new("Close tab")
                    .shortcut_text(ui.ctx().format_shortcut(&CLOSE_SHORTCUT));
                if ui.add_enabled(!self.tabs.is_empty(), close).clicked() {
                    self.close_tab(self.active, ui.ctx());
                }
                let close_all = egui::Button::new("Close all tabs")
                    .shortcut_text(ui.ctx().format_shortcut(&CLOSE_ALL_SHORTCUT));
                if ui.add_enabled(!self.tabs.is_empty(), close_all).clicked() {
                    self.close_all_tabs(ui.ctx());
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
        if clear_recent {
            self.recent.clear();
        }
        if reset_colors {
            self.set_palette(None);
        }
        if let Some(path) = open_recent {
            self.open(&path);
        }
    }
}
