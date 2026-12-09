mod document;
mod fonts;
mod menu;
mod paths;
mod recent;
mod shortcuts;
mod start_screen;
mod tab_bar;
mod tabs;
#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use egui_file_dialog::FileDialog;

use gdsii::{gds::GDSII, parser::GDSIIParser};

use crate::lyp::LayerPalette;

pub use fonts::install_fonts;
pub use recent::RecentFiles;

use paths::canonical;
use shortcuts::*;
use start_screen::{StartAction, get_started};
use tab_bar::TAB_BAR_HEIGHT;
use tabs::Tab;

/// The eframe app: menu bar, file dialog, and one tab per open document.
pub struct App {
    tabs: Vec<Tab>,
    /// Index into `tabs` of the tab being shown (meaningless while `tabs` is empty).
    active: usize,
    /// Source of unique document ids; never reused, so a new tab can't pick up
    /// widget state left behind by a closed one.
    next_doc_id: u64,
    file_dialog: FileDialog,
    /// Shown in a popup until dismissed.
    error: Option<String>,
    /// Last title sent to the window, to only send it when it changes.
    title: String,
    recent: RecentFiles,
    /// Layer names and colors from a KLayout `.lyp` file, shared by all tabs.
    palette: Option<Arc<LayerPalette>>,
    lyp_dialog: FileDialog,
}

/// Storage key of the last loaded `.lyp` file's path, reloaded on startup.
pub const LYP_STORAGE_KEY: &str = "layer_properties";

impl App {
    /// `initial`: a file already loaded from the command line, with its name.
    /// `recent`: the recent-files list saved by the previous session.
    pub fn new(initial: Option<(GDSII, String)>, recent: RecentFiles) -> Self {
        let start_dir = std::env::current_dir().unwrap_or_default();
        let mut app = Self {
            tabs: vec![],
            active: 0,
            next_doc_id: 0,
            title: String::new(),
            file_dialog: FileDialog::new()
                .title("Open GDSII files")
                .initial_directory(start_dir)
                .add_file_filter_extensions("GDSII", vec!["gds", "gds2", "gdsii", "GDS"])
                .default_file_filter("GDSII"),
            lyp_dialog: FileDialog::new()
                .title("Load layer colors")
                .initial_directory(std::env::current_dir().unwrap_or_default())
                .add_file_filter_extensions("KLayout layer properties", vec!["lyp"])
                .default_file_filter("KLayout layer properties"),
            error: None,
            recent,
            palette: None,
        };
        if let Some((gds, name)) = initial {
            app.recent.add(Path::new(&name));
            app.add_tab(gds, name);
        }
        app
    }

    /// Opens `path` in a new tab and switches to it. A file that is already
    /// open is not loaded again: its tab is brought to the front instead.
    fn open(&mut self, path: &Path) {
        let key = canonical(path);
        if let Some(index) = self.tabs.iter().position(|t| t.doc().is_some_and(|d| d.path == key)) {
            self.active = index;
            self.recent.add(path);
            return;
        }
        match load(path) {
            Ok(gds) => {
                self.recent.add(path);
                self.add_tab(gds, path.display().to_string());
            }
            Err(e) => {
                // A recent file that has since been deleted or moved: forget it.
                if !path.exists() {
                    self.recent.remove(path);
                }
                self.report_error(format!("Cannot open {}:\n{e}", path.display()));
            }
        }
    }

    /// Loads a KLayout `.lyp` file and recolors every open tab with it; also
    /// used for tabs opened later. On error the current colors stay.
    pub fn load_layer_properties(&mut self, path: &Path) {
        match LayerPalette::load(&canonical(path)) {
            Ok(palette) => self.set_palette(Some(Arc::new(palette))),
            Err(e) => self.report_error(format!("Cannot load layer colors from {}:\n{e}", path.display())),
        }
    }

    /// `None`: back to the built-in colors.
    fn set_palette(&mut self, palette: Option<Arc<LayerPalette>>) {
        for tab in &mut self.tabs {
            if let Tab::Doc(doc) = tab {
                doc.set_palette(palette.clone());
            }
        }
        self.palette = palette;
    }

    /// Opens every file picked in the dialog, each in its own tab.
    fn open_all(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            self.open(&path);
        }
    }

    /// Shows `message` in the error popup, after any error not yet dismissed
    /// (several files may fail in one multi-file open).
    fn report_error(&mut self, message: String) {
        match &mut self.error {
            Some(existing) => {
                existing.push_str("\n\n");
                existing.push_str(&message);
            }
            None => self.error = Some(message),
        }
    }

    /// Window title follows the active tab.
    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match self.tabs.get(self.active).and_then(Tab::doc) {
            Some(doc) => format!("GDS viewer — {}", doc.file_name),
            None => "GDS viewer".to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn error_popup(&mut self, ctx: &egui::Context) {
        let Some(message) = &self.error else { return };
        let mut close = false;
        egui::Window::new("Error")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(message);
                if ui.button("OK").clicked() {
                    close = true;
                }
            });
        if close {
            self.error = None;
        }
    }
}

/// Reads and parses a GDSII file. The parser still panics on records it doesn't
/// support; that is turned into an error here so a bad file can't close the app.
fn load(path: &Path) -> Result<GDSII, String> {
    match std::panic::catch_unwind(|| GDSIIParser::parse(path)) {
        Ok(Ok(gds)) => Ok(gds),
        Ok(Err(io)) => Err(io.to_string()),
        Err(panic) => Err(panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "unsupported or corrupt file".to_string())),
    }
}

impl eframe::App for App {
    /// Called by eframe on exit and every few seconds.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, RecentFiles::STORAGE_KEY, &self.recent);
        let lyp: Option<&PathBuf> = self.palette.as_ref().map(|p| &p.path);
        eframe::set_value(storage, LYP_STORAGE_KEY, &lyp);
    }

    /// Don't restore egui's widget state: tab ids restart at 0 every run, so a
    /// new tab would pick up the panel state of an old session's tab.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ui.input_mut(|i| i.consume_shortcut(&OPEN_SHORTCUT)) {
            self.file_dialog.pick_multiple();
        }
        if ui.input_mut(|i| i.consume_shortcut(&NEW_TAB_SHORTCUT)) {
            self.new_tab();
        }
        // Shift variants first: the plain shortcut would also match them.
        // Consumed here, before any widget, so Tab isn't also used to move
        // keyboard focus.
        if ui.input_mut(|i| i.consume_shortcut(&PREV_TAB_SHORTCUT)) {
            self.cycle_tab(-1);
        } else if ui.input_mut(|i| i.consume_shortcut(&NEXT_TAB_SHORTCUT)) {
            self.cycle_tab(1);
        }
        // Ctrl+Shift+W first: Ctrl+W would also match it.
        if ui.input_mut(|i| i.consume_shortcut(&CLOSE_ALL_SHORTCUT)) {
            self.close_all_tabs(&ctx);
        } else if ui.input_mut(|i| i.consume_shortcut(&CLOSE_SHORTCUT)) {
            self.close_tab(self.active, &ctx);
        }

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        if !self.tabs.is_empty() {
            egui::Panel::top("tabs")
                .exact_size(TAB_BAR_HEIGHT)
                .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
                .show(ui, |ui| self.tab_bar(ui));
        }

        self.file_dialog.update(&ctx);
        if let Some(paths) = self.file_dialog.take_picked_multiple() {
            self.open_all(paths);
        }
        self.lyp_dialog.update(&ctx);
        if let Some(path) = self.lyp_dialog.take_picked() {
            self.load_layer_properties(&path);
        }
        self.error_popup(&ctx);
        self.update_title(&ctx);

        match self.tabs.get_mut(self.active) {
            Some(Tab::Doc(doc)) => doc.ui(ui),
            // No tabs at all, or an empty tab: the start screen.
            Some(Tab::Start { .. }) | None => {
                let mut action = None;
                egui::CentralPanel::default().show(ui, |ui| {
                    // "Ctrl+O" → "ctrl-o", editor style.
                    let shortcut = ctx.format_shortcut(&OPEN_SHORTCUT).to_lowercase().replace('+', "-");
                    action = get_started(ui, &shortcut, &self.recent);
                });
                match action {
                    Some(StartAction::Open) => self.file_dialog.pick_multiple(),
                    Some(StartAction::OpenRecent(path)) => self.open(&path),
                    None => {}
                }
            }
        }
    }
}
