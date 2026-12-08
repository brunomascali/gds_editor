use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use egui::{Color32, Id, Key, KeyboardShortcut, Mesh, Modifiers, Sense, Stroke, ecolor::Hsva};
use egui_file_dialog::FileDialog;

use gdsii::gds::{GDSII, GDSIIParser};

use crate::{
    camera::Camera,
    lyp::{LayerPalette, LayerProps},
    scene::{LayerKey, Scene, ShapeId, top_cells},
};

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

/// One tab: an open document, or an empty tab (Ctrl+T) showing the start
/// screen. Opening a file while an empty tab is active fills that tab.
enum Tab {
    Start { id: Id },
    Doc(Document),
}

impl Tab {
    fn id(&self) -> Id {
        match self {
            Tab::Start { id } => *id,
            Tab::Doc(doc) => doc.id,
        }
    }

    fn doc(&self) -> Option<&Document> {
        match self {
            Tab::Doc(doc) => Some(doc),
            Tab::Start { .. } => None,
        }
    }

    /// Text shown on the tab, and its hover text.
    fn label(&self) -> (String, String) {
        match self {
            Tab::Start { .. } => ("New Tab".into(), "New Tab".into()),
            Tab::Doc(doc) => (display_name(Path::new(&doc.file_name)), doc.file_name.clone()),
        }
    }
}

/// Files opened recently, newest first. Saved between sessions with eframe's
/// storage (see `App::save` and `main`).
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RecentFiles {
    paths: Vec<PathBuf>,
}

impl RecentFiles {
    pub const STORAGE_KEY: &str = "recent_files";
    const MAX: usize = 10;

    /// Moves `path` to the front (stored as an absolute path, so it can be
    /// reopened whatever folder the app is started from).
    pub fn add(&mut self, path: &Path) {
        let path = canonical(path);
        self.paths.retain(|p| *p != path);
        self.paths.insert(0, path);
        self.paths.truncate(Self::MAX);
    }

    pub fn remove(&mut self, path: &Path) {
        self.paths.retain(|p| p != path);
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

/// Absolute path with `.`/`..` and symlinks resolved, so the same file reached
/// by different paths compares equal. Falls back to `path` as given if the
/// file can't be resolved (e.g. it doesn't exist).
fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// File name of `path` for display, falling back to the whole path.
fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

const OPEN_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const NEW_TAB_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::T);
const CLOSE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::W);
const CLOSE_ALL_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::W);
// Ctrl, not Cmd, also on macOS: Cmd+Tab is the system app switcher.
const NEXT_TAB_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::Tab);
const PREV_TAB_SHORTCUT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::Tab);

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

    /// Shows a newly opened document: in the active tab if that is an empty
    /// tab, otherwise in a new tab at the end.
    fn add_tab(&mut self, gds: GDSII, name: String) {
        let id = self.next_tab_id();
        let mut doc = Document::new(gds, name, id);
        doc.path = canonical(Path::new(&doc.file_name));
        if self.palette.is_some() {
            doc.set_palette(self.palette.clone());
        }
        match self.tabs.get_mut(self.active) {
            Some(tab @ Tab::Start { .. }) => *tab = Tab::Doc(doc),
            _ => {
                self.tabs.push(Tab::Doc(doc));
                self.active = self.tabs.len() - 1;
            }
        }
    }

    /// Opens an empty tab with the start screen (Ctrl+T) and switches to it.
    fn new_tab(&mut self) {
        let id = self.next_tab_id();
        self.tabs.push(Tab::Start { id });
        self.active = self.tabs.len() - 1;
    }

    /// Moves `step` tabs right (negative: left), wrapping around at the ends.
    fn cycle_tab(&mut self, step: isize) {
        let n = self.tabs.len() as isize;
        if n > 0 {
            self.active = (self.active as isize + step).rem_euclid(n) as usize;
        }
    }

    fn next_tab_id(&mut self) -> Id {
        let id = Id::unique(("tab", self.next_doc_id));
        self.next_doc_id += 1;
        id
    }

    /// Closes tab `index`. Removing the `Document` from `tabs` drops it, which
    /// frees the parsed GDSII, the scene geometry and the layer styles; the
    /// widget state egui kept for it is removed explicitly.
    fn close_tab(&mut self, index: usize, ctx: &egui::Context) {
        if index >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(index);
        if let Tab::Doc(doc) = &tab {
            doc.forget_ui_state(ctx);
        }
        drop(tab);

        // Keep showing the same tab if it was after the closed one; if the
        // active tab itself was closed, show its right neighbour (or the new last).
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
    }

    /// Closes every tab, freeing each document the same way `close_tab` does.
    fn close_all_tabs(&mut self, ctx: &egui::Context) {
        while !self.tabs.is_empty() {
            self.close_tab(self.tabs.len() - 1, ctx);
        }
        self.active = 0;
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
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

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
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

/// Name of the embedded bold font, used both as font-data key and family name.
const BOLD_FONT: &str = "DejaVuSans-Bold";

fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name(BOLD_FONT.into())
}

/// Adds a real bold font as the `bold_family()` font family (egui's default
/// fonts have no bold face). Call once at startup.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        BOLD_FONT.into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/DejaVuSans-Bold.ttf"
        ))),
    );
    // Glyphs DejaVu lacks (emoji, egui icons) fall back to the regular fonts.
    let mut family = vec![BOLD_FONT.to_string()];
    family.extend(fonts.families[&egui::FontFamily::Proportional].iter().cloned());
    fonts.families.insert(bold_family(), family);
    ctx.set_fonts(fonts);
}

const TAB_BAR_HEIGHT: f32 = 30.0;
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

/// Label size when the file gives no usable size (no MAG, or no units).
const LABEL_FONT_SIZE: f32 = 13.0;
/// Labels never get smaller than this on screen, so they stay readable zoomed out…
const MIN_LABEL_PX: f32 = 10.0;
/// …nor larger than this, so zooming far in doesn't lay out giant text.
const MAX_LABEL_PX: f32 = 400.0;

/// On-screen text height of a label. MAG is the text height in user units;
/// `user_unit` (from UNITS) is one database unit expressed in user units, so
/// the height in database units is `magnification / user_unit`, and `scale`
/// (screen points per database unit) turns that into points.
fn label_size_px(magnification: f64, user_unit: f64, scale: f64) -> f32 {
    if magnification > 0.0 && user_unit > 0.0 {
        let px = (magnification / user_unit * scale) as f32;
        px.clamp(MIN_LABEL_PX, MAX_LABEL_PX)
    } else {
        LABEL_FONT_SIZE
    }
}

/// Text labels are drawn at their real size (see `label_size_px`), so they
/// zoom with the geometry. The anchor is marked with a small cross; the text
/// sits to its upper right.
fn draw_labels<'a>(
    painter: &egui::Painter,
    labels: impl Iterator<Item = (&'a crate::scene::Label, Color32)>,
    cam: &Camera,
    rect: egui::Rect,
    user_unit: f64,
) {
    let shadow = Color32::from_black_alpha(200);

    for (label, text_color) in labels {
        let marker = Stroke::new(1.0, text_color);
        let p = [label.position[0] as f32, label.position[1] as f32];
        let anchor = cam.world_to_screen(p, rect);
        let size = label_size_px(label.magnification, user_unit, cam.scale);
        // Skip labels whose anchor is so far outside the canvas that even
        // long text at this size couldn't reach into it.
        if !rect.expand(200.0 + 30.0 * size).contains(anchor) {
            continue;
        }
        let font = egui::FontId::proportional(size);

        let r = 3.0;
        painter.line_segment([anchor - egui::vec2(r, 0.0), anchor + egui::vec2(r, 0.0)], marker);
        painter.line_segment([anchor - egui::vec2(0.0, r), anchor + egui::vec2(0.0, r)], marker);

        // 1 px dark shadow keeps the text readable on any layer color.
        let text_pos = anchor + egui::vec2(4.0, -2.0);
        let align = egui::Align2::LEFT_BOTTOM;
        painter.text(text_pos + egui::vec2(1.0, 1.0), align, &label.text, font.clone(), shadow);
        painter.text(text_pos, align, &label.text, font.clone(), text_color);
    }
}

/// What the start screen asked for.
enum StartAction {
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
fn get_started(ui: &mut egui::Ui, shortcut: &str, recent: &RecentFiles) -> Option<StartAction> {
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

/// One open GDSII file and its view state.
pub struct Document {
    /// Unique per tab; salts this document's widget ids so tabs don't share
    /// collapsed/scrolled state.
    id: Id,
    /// Every egui id this document stored widget state under, so it can be
    /// removed from egui's memory when the tab is closed.
    ui_state_ids: HashSet<Id>,
    gds: GDSII,
    file_name: String,
    /// `canonical()` form of the file's path: identifies the file, so it isn't
    /// opened twice.
    path: PathBuf,
    scene: Scene,
    styles: BTreeMap<LayerKey, LayerStyle>,
    camera: Option<Camera>,
    cursor_world: Option<[f64; 2]>,
    selection: Vec<ShapeId>,
    label_styles: BTreeMap<i16, LabelGroupStyle>,
    /// One flag per label (parallel to `scene.labels`).
    labels_visible: Vec<bool>,
    /// Cells no SREF refers to; listed first in the cell selector.
    top_cells: Vec<String>,
    /// Layer names and colors from a `.lyp` file, if one is loaded.
    palette: Option<Arc<LayerPalette>>,
}

pub struct LayerStyle {
    /// From the `.lyp` file, if it names the layer.
    pub name: Option<String>,
    pub fill: Color32,
    pub outline: Color32,
    pub visible: bool,
    /// One flag per polygon of the layer (parallel to `LayerGeometry::outlines`).
    pub shapes_visible: Vec<bool>,
}

/// Opacity of layer fills, so overlapping layers stay visible.
const FILL_ALPHA: u8 = 80;

fn fill_from(c: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), FILL_ALPHA)
}

impl LayerStyle {
    /// Style from the `.lyp` entry for the layer if there is one, else a
    /// built-in color spread by layer number.
    fn new(key: LayerKey, shape_count: usize, props: Option<&LayerProps>) -> Self {
        let mut style = Self {
            name: None,
            fill: Color32::TRANSPARENT,
            outline: Color32::TRANSPARENT,
            visible: true,
            shapes_visible: vec![true; shape_count],
        };
        style.apply(key, props);
        style
    }

    /// Sets name, colors and visibility; per-polygon visibility is kept.
    fn apply(&mut self, key: LayerKey, props: Option<&LayerProps>) {
        let hue = (key.layer as f32 * 0.618_034 + key.datatype as f32 * 0.1).fract();
        let builtin: Color32 = Hsva::new(hue, 0.65, 0.95, 1.0).into();
        let (frame, fill) = match props {
            // Either color stands in for the other if the file gives only one.
            Some(p) => (p.frame.or(p.fill), p.fill.or(p.frame)),
            None => (None, None),
        };
        self.name = props.and_then(|p| p.name.clone());
        self.outline = frame.unwrap_or(builtin);
        self.fill = fill_from(fill.unwrap_or(builtin));
        self.visible = props.is_none_or(|p| p.visible);
    }
}


/// Color and visibility of one group of labels (one text type).
pub struct LabelGroupStyle {
    pub color: Color32,
    pub visible: bool,
}

impl LabelGroupStyle {
    fn default_for(text_type: i16) -> Self {
        // Light colors, spread by text type, so labels read on dark backgrounds.
        let hue = (0.15 + text_type as f32 * 0.618_034).fract();
        Self {
            color: Hsva::new(hue, 0.35, 1.0, 1.0).into(),
            visible: true,
        }
    }
}

const CLICK_TOLERANCE_PX: f64 = 4.0;

impl Document {
    pub fn new(gds: GDSII, file_name: String, id: Id) -> Self {
        let top_cells = top_cells(&gds.library);
        // Fall back to the first cell if every cell is referenced (cyclic file).
        let first = top_cells
            .first()
            .or(gds.library.cells.first().map(|c| &c.name))
            .cloned()
            .unwrap_or_default();
        let mut app = Self {
            id,
            ui_state_ids: HashSet::new(),
            scene: Scene::build(&gds.library, &first),
            gds,
            path: PathBuf::from(&file_name),
            file_name,
            styles: BTreeMap::new(),
            camera: None,
            cursor_world: None,
            selection: vec![],
            label_styles: BTreeMap::new(),
            labels_visible: vec![],
            top_cells,
            palette: None,
        };
        app.sync_styles();
        app
    }

    /// Removes the widget state egui stored for this document (collapsing
    /// headers and scroll positions in the layer panel).
    fn forget_ui_state(&self, ctx: &egui::Context) {
        for &id in &self.ui_state_ids {
            if let Some(state) = egui::collapsing_header::CollapsingState::load(ctx, id) {
                state.remove(ctx);
            }
            ctx.data_mut(|d| d.remove::<egui::scroll_area::State>(id));
        }
    }

    /// Renders `cell` instead of the current one.
    fn set_cell(&mut self, cell: &str) {
        self.scene = Scene::build(&self.gds.library, cell);
        self.sync_styles();
        self.selection.clear(); // ShapeIds point into the old scene
        self.camera = None; // fit the new cell on the next frame
    }

    /// Makes `styles` match the scene's layers. Layer color and visibility are
    /// kept across cell changes; per-polygon visibility starts over, because
    /// the polygons are different.
    fn sync_styles(&mut self) {
        let mut old = std::mem::take(&mut self.styles);
        for (key, geom) in &self.scene.layers {
            let n = geom.outlines.len();
            let style = match old.remove(key) {
                Some(mut s) => {
                    s.shapes_visible = vec![true; n];
                    s
                }
                None => LayerStyle::new(*key, n, self.layer_props(*key)),
            };
            self.styles.insert(*key, style);
        }

        let mut old = std::mem::take(&mut self.label_styles);
        for &text_type in self.scene.label_groups.keys() {
            let style = old
                .remove(&text_type)
                .unwrap_or_else(|| LabelGroupStyle::default_for(text_type));
            self.label_styles.insert(text_type, style);
        }
        self.labels_visible = vec![true; self.scene.labels.len()];
    }

    /// The `.lyp` entry for `key`, if a palette is loaded and lists it.
    fn layer_props(&self, key: LayerKey) -> Option<&LayerProps> {
        self.palette.as_ref()?.layers.get(&key)
    }

    /// Recolors every layer from `palette` (`None`: built-in colors).
    fn set_palette(&mut self, palette: Option<Arc<LayerPalette>>) {
        self.palette = palette;
        let palette = self.palette.as_deref();
        for (key, style) in &mut self.styles {
            style.apply(*key, palette.and_then(|p| p.layers.get(key)));
        }
    }

    /// "metal1 (11 / 0)", or "11 / 0" for a layer without a name.
    fn layer_text(&self, key: LayerKey) -> String {
        match self.styles.get(&key).and_then(|s| s.name.as_deref()) {
            Some(name) => format!("{name} ({} / {})", key.layer, key.datatype),
            None => format!("{} / {}", key.layer, key.datatype),
        }
    }

    fn cell_selector(&mut self, ui: &mut egui::Ui) {
        let mut chosen = self.scene.cell.clone();
        ui.horizontal(|ui| {
            ui.label("Cell");
            egui::ComboBox::from_id_salt("cell")
                .selected_text(&chosen)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    // Top cells first, then the rest in file order.
                    for name in &self.top_cells {
                        ui.selectable_value(&mut chosen, name.clone(), format!("{name}  (top)"));
                    }
                    for cell in &self.gds.library.cells {
                        if !self.top_cells.contains(&cell.name) {
                            ui.selectable_value(&mut chosen, cell.name.clone(), &cell.name);
                        }
                    }
                });
        });
        if chosen != self.scene.cell {
            self.set_cell(&chosen);
        }
    }

    fn on_click(&mut self, world: [f64; 2], tolerance: f64, add: bool) {
        let hit = self
            .scene
            .hit_test(world, tolerance, |id| self.is_visible(id));
        self.select(hit, add);
    }

    /// `add` (shift) toggles `hit` in the selection instead of replacing it.
    fn select(&mut self, hit: Option<ShapeId>, add: bool) {
        match (hit, add) {
            (Some(id), true) => {
                if let Some(i) = self.selection.iter().position(|s| *s == id) {
                    self.selection.remove(i);
                } else {
                    self.selection.push(id);
                }
            }
            (Some(id), false) => self.selection = vec![id],
            (None, false) => self.selection.clear(),
            (None, true) => {}
        }
    }

    fn is_visible(&self, id: ShapeId) -> bool {
        let style = &self.styles[&id.key];
        style.visible && style.shapes_visible[id.index]
    }

    fn is_label_visible(&self, index: usize) -> bool {
        let group = &self.label_styles[&self.scene.labels[index].text_type];
        group.visible && self.labels_visible[index]
    }

    /// Labels grouped by text type, laid out like the layer list: a checkbox
    /// and color per group, expanding to one checkbox per label. Clicking a
    /// label's text centers the view on it.
    fn label_panel(&mut self, ui: &mut egui::Ui) {
        if self.scene.labels.is_empty() {
            ui.weak("No labels in this cell");
            return;
        }
        ui.horizontal(|ui| {
            if ui.button("All").clicked() {
                self.label_styles.values_mut().for_each(|s| s.visible = true);
            }
            if ui.button("None").clicked() {
                self.label_styles.values_mut().for_each(|s| s.visible = false);
            }
        });
        ui.separator();

        let mut focus: Option<[f64; 2]> = None;
        for (text_type, indices) in &self.scene.label_groups {
            let style = self
                .label_styles
                .get_mut(text_type)
                .expect("sync_styles keeps one style per group");
            let id = self.id.with(("label group", *text_type));
            self.ui_state_ids.insert(id);

            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    ui.checkbox(&mut style.visible, "");
                    ui.color_edit_button_srgba(&mut style.color);
                    let shown = indices.iter().filter(|&&i| self.labels_visible[i]).count();
                    let total = indices.len();
                    ui.label(format!("texttype {text_type}"));
                    ui.weak(if shown == total {
                        format!("({total})")
                    } else {
                        format!("({shown} of {total})")
                    });
                })
                .body(|ui| {
                    ui.add_enabled_ui(style.visible, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button("Show all").clicked() {
                                indices.iter().for_each(|&i| self.labels_visible[i] = true);
                            }
                            if ui.small_button("Hide all").clicked() {
                                indices.iter().for_each(|&i| self.labels_visible[i] = false);
                            }
                        });

                        let row_height = ui.spacing().interact_size.y;
                        // Same id ScrollArea derives from `id_salt` on this ui.
                        self.ui_state_ids.insert(ui.make_persistent_id(id));
                        egui::ScrollArea::vertical()
                            .id_salt(id)
                            .max_height(240.0)
                            .show_rows(ui, row_height, indices.len(), |ui, rows| {
                                for &index in &indices[rows] {
                                    let label = &self.scene.labels[index];
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut self.labels_visible[index], "");
                                        if ui
                                            .selectable_label(false, &label.text)
                                            .on_hover_text("Center the view on this label")
                                            .clicked()
                                        {
                                            focus = Some(label.position);
                                        }
                                    });
                                }
                            });
                    });
                });
        }

        if let (Some(position), Some(cam)) = (focus, self.camera.as_mut()) {
            cam.center = position;
        }
    }

    /// Left panel: cell selector, then the collapsible Labels and Layers
    /// sections in one scroll area.
    fn layer_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0); // keep the selector off the window's top edge
        self.cell_selector(ui);
        ui.separator();

        let scroll_salt = self.id.with("side panel");
        // Same id ScrollArea derives from `id_salt` on this ui.
        self.ui_state_ids.insert(ui.make_persistent_id(scroll_salt));
        egui::ScrollArea::vertical()
            .id_salt(scroll_salt)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.section(ui, "Labels", Self::label_panel);
                self.section(ui, "Layers", Self::layer_list);
            });
    }

    /// A collapsible section of the left panel, open by default.
    fn section(&mut self, ui: &mut egui::Ui, title: &str, add: fn(&mut Self, &mut egui::Ui)) {
        let salt = self.id.with(("section", title));
        // Same id CollapsingHeader derives from `id_salt` on this ui.
        self.ui_state_ids.insert(ui.make_persistent_id(salt));
        egui::CollapsingHeader::new(egui::RichText::new(title).heading())
            .id_salt(salt)
            .default_open(true)
            .show(ui, |ui| add(self, ui));
    }

    fn layer_list(&mut self, ui: &mut egui::Ui) {
        if let Some(palette) = &self.palette {
            ui.weak(format!("Colors: {}", display_name(&palette.path)))
                .on_hover_text(palette.path.display().to_string());
        }
        ui.horizontal(|ui| {
            if ui.button("All").clicked() {
                self.styles.values_mut().for_each(|s| s.visible = true);
            }
            if ui.button("None").clicked() {
                self.styles.values_mut().for_each(|s| s.visible = false);
            }
        });
        ui.separator();
        let um2 = (self.gds.library.db_unit / 1e-6).powi(2); // db units² → µm²
        let shift = ui.input(|i| i.modifiers.shift);
        // Selection changes are applied after the loop, which borrows self.styles.
        let mut clicked: Option<ShapeId> = None;

        for (key, style) in self.styles.iter_mut() {
            let geom = &self.scene.layers[key];
            let id = self.id.with(("layer", key.layer, key.datatype));
            self.ui_state_ids.insert(id);

            egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                id,
                false,
            )
            .show_header(ui, |ui| {
                ui.checkbox(&mut style.visible, "");
                if ui.color_edit_button_srgba(&mut style.outline).changed() {
                    style.fill = fill_from(style.outline);
                }
                let shown = style.shapes_visible.iter().filter(|v| **v).count();
                let total = style.shapes_visible.len();
                let numbers = format!("{} / {}", key.layer, key.datatype);
                match &style.name {
                    Some(name) => {
                        ui.label(name);
                        ui.weak(numbers);
                    }
                    None => {
                        ui.label(numbers);
                    }
                }
                ui.weak(if shown == total {
                    format!("({total})")
                } else {
                    format!("({shown} of {total})")
                });
            })
            .body(|ui| {
                ui.add_enabled_ui(style.visible, |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("Show all").clicked() {
                            style.shapes_visible.fill(true);
                        }
                        if ui.small_button("Hide all").clicked() {
                            style.shapes_visible.fill(false);
                        }
                    });

                    // Only the rows in view are laid out, so long layers stay cheap.
                    let row_height = ui.spacing().interact_size.y;
                    // Same id ScrollArea derives from `id_salt` on this ui.
                    self.ui_state_ids.insert(ui.make_persistent_id(id));
                    egui::ScrollArea::vertical()
                        .id_salt(id)
                        .max_height(240.0)
                        .show_rows(ui, row_height, geom.outlines.len(), |ui, rows| {
                            for index in rows {
                                let shape = ShapeId { key: *key, index };
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut style.shapes_visible[index], "");
                                    let label = format!(
                                        "#{index} · {} pts · {:.3} µm²",
                                        geom.outlines[index].len(),
                                        geom.areas[index] * um2,
                                    );
                                    let selected = self.selection.contains(&shape);
                                    if ui.selectable_label(selected, label).clicked() {
                                        clicked = Some(shape);
                                    }
                                });
                            }
                        });
                });
            });
        }

        if let Some(shape) = clicked {
            self.select(Some(shape), shift);
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(&self.file_name);
            ui.separator();
            ui.label(format!("cell: {}", self.scene.cell));
            ui.separator();
            if let Some(p) = self.cursor_world {
                // db units → µm
                let um = self.gds.library.db_unit / 1e-6;
                ui.label(format!("x {:.3} µm  y {:.3} µm", p[0] * um, p[1] * um));
            }
            match self.selection.as_slice() {
                [] => {}
                [id] => {
                    let n = self.scene.layers[&id.key].outlines[id.index].len();
                    ui.separator();
                    ui.label(format!("selected: layer {} · {n} vertices", self.layer_text(id.key)));
                }
                many => {
                    ui.separator();
                    ui.label(format!("selected: {} shapes", many.len()));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label("drag: pan · scroll: zoom · F: fit · click: select · Esc: deselect");
            });
        });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, Color32::from_gray(15));

        let fit = ui.input(|i| i.key_pressed(Key::F));
        let cam = self
            .camera
            .get_or_insert_with(|| Camera::fit(self.scene.bbox, rect));
        if fit {
            *cam = Camera::fit(self.scene.bbox, rect);
        }

        if resp.dragged() {
            cam.pan(resp.drag_delta());
        }
        self.cursor_world = resp.hover_pos().map(|p| cam.screen_to_world(p, rect));
        if let Some(hover) = resp.hover_pos() {
            let (pinch, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta().y));
            let factor = pinch as f64 * (scroll as f64 / 200.0).exp();
            if factor != 1.0 {
                cam.zoom_at(factor, hover, rect);
            }
        }

        // `cam` borrows self.camera, so read what the click needs, then release it.
        let click = resp
            .clicked()
            .then(|| resp.interact_pointer_pos())
            .flatten()
            .map(|pos| {
                (
                    cam.screen_to_world(pos, rect),
                    CLICK_TOLERANCE_PX / cam.scale,
                )
            });
        if let Some((world, tolerance)) = click {
            let shift = ui.input(|i| i.modifiers.shift);
            self.on_click(world, tolerance, shift);
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.selection.clear();
        }
        let cam = self.camera.as_ref().expect("camera set above");

        let painter = painter.with_clip_rect(rect);
        for (key, geom) in &self.scene.layers {
            let style = &self.styles[key];
            if !style.visible {
                continue;
            }

            let mut mesh = Mesh::default();
            mesh.reserve_vertices(geom.vertices.len());
            for v in &geom.vertices {
                mesh.colored_vertex(cam.world_to_screen(*v, rect), style.fill);
            }
            if style.shapes_visible.iter().all(|v| *v) {
                mesh.indices = geom.indices.clone();
            } else {
                for (range, _) in geom
                    .index_ranges
                    .iter()
                    .zip(&style.shapes_visible)
                    .filter(|(_, v)| **v)
                {
                    mesh.indices.extend_from_slice(&geom.indices[range.clone()]);
                }
            }
            painter.add(egui::Shape::mesh(mesh));

            let stroke = Stroke::new(1.0, style.outline);
            for (ring, _) in geom
                .outlines
                .iter()
                .zip(&style.shapes_visible)
                .filter(|(_, v)| **v)
            {
                let pts = ring.iter().map(|p| cam.world_to_screen(*p, rect)).collect();
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
        }

        let labels = (0..self.scene.labels.len())
            .filter(|&i| self.is_label_visible(i))
            .map(|i| {
                let label = &self.scene.labels[i];
                (label, self.label_styles[&label.text_type].color)
            });
        draw_labels(&painter, labels, cam, rect, self.gds.library.user_unit);

        // Selection on top of everything.
        let highlight = Stroke::new(2.5, Color32::WHITE);
        for id in &self.selection {
            let ring = &self.scene.layers[&id.key].outlines[id.index];
            let pts = ring.iter().map(|p| cam.world_to_screen(*p, rect)).collect();
            painter.add(egui::Shape::closed_line(pts, highlight));
        }
    }
}

impl Document {
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("layers")
            .resizable(true)
            .show(ui, |ui| self.layer_panel(ui));
        // Hidden shapes can't stay selected.
        let selection = std::mem::take(&mut self.selection);
        self.selection = selection.into_iter().filter(|id| self.is_visible(*id)).collect();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.canvas(ui));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_tabs(names: &[&str]) -> App {
        let mut app = App::new(None, RecentFiles::default());
        for name in names {
            app.add_tab(GDSII::new(), name.to_string());
        }
        app
    }

    fn names(app: &App) -> Vec<&str> {
        app.tabs.iter().map(|t| t.doc().unwrap().file_name.as_str()).collect()
    }

    #[test]
    fn closing_tabs_keeps_a_sensible_active_tab() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b", "c", "d"]);
        assert_eq!(app.active, 3, "a new tab becomes active");

        app.active = 2; // "c"
        app.close_tab(0, &ctx); // close a tab before the active one
        assert_eq!(names(&app), ["b", "c", "d"]);
        assert_eq!(app.tabs[app.active].doc().unwrap().file_name, "c", "still showing c");

        app.close_tab(app.active, &ctx); // close the active tab: its right neighbour
        assert_eq!(names(&app), ["b", "d"]);
        assert_eq!(app.tabs[app.active].doc().unwrap().file_name, "d");

        app.close_tab(app.active, &ctx); // close the last tab while active
        assert_eq!(app.tabs[app.active].doc().unwrap().file_name, "b");

        app.close_tab(7, &ctx); // out of range: ignored
        app.close_tab(0, &ctx);
        assert!(app.tabs.is_empty());
        app.close_tab(0, &ctx); // nothing open: no panic
    }

    #[test]
    fn close_all_tabs_frees_every_document() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b", "c"]);
        let ids: Vec<Id> = app.tabs.iter().map(|t| t.id().with("state")).collect();
        for (tab, &id) in app.tabs.iter_mut().zip(&ids) {
            let Tab::Doc(doc) = tab else { unreachable!() };
            let mut state =
                egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, id, false);
            state.set_open(true);
            state.store(&ctx);
            doc.ui_state_ids.insert(id);
        }

        app.close_all_tabs(&ctx);
        assert!(app.tabs.is_empty());
        assert_eq!(app.active, 0);
        assert!(ids.iter().all(|&id| egui::collapsing_header::CollapsingState::load(&ctx, id).is_none()));

        app.close_all_tabs(&ctx); // nothing open: no panic
        app.add_tab(GDSII::new(), "d".into());
        assert_eq!((app.tabs.len(), app.active), (1, 0));
    }

    #[test]
    fn tab_ids_are_unique_and_never_reused() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b"]);
        let first = app.tabs[0].id();
        app.close_tab(0, &ctx);
        app.add_tab(GDSII::new(), "c".into());
        assert!(app.tabs.iter().all(|t| t.id() != first));
        assert_ne!(app.tabs[0].id(), app.tabs[1].id());
    }

    #[test]
    fn closing_a_tab_removes_its_egui_state() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b"]);

        // Simulate widget state both tabs stored while shown.
        let mut ids = vec![];
        for tab in &mut app.tabs {
            let Tab::Doc(doc) = tab else { unreachable!() };
            let id = doc.id.with("some layer");
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
                &ctx, id, false,
            );
            state.set_open(true);
            state.store(&ctx);
            ctx.data_mut(|d| d.insert_persisted(id, egui::scroll_area::State::default()));
            doc.ui_state_ids.insert(id);
            ids.push(id);
        }

        app.close_tab(0, &ctx);

        let has_state = |id| {
            egui::collapsing_header::CollapsingState::load(&ctx, id).is_some()
                || ctx.data_mut(|d| d.get_persisted::<egui::scroll_area::State>(id).is_some())
        };
        assert!(!has_state(ids[0]), "closed tab's state is gone");
        assert!(has_state(ids[1]), "other tab's state is untouched");
    }

    /// Cell "top" with labels of text types 0 and 63, placing cell "sub"
    /// which has one more label of type 0.
    fn labelled_doc() -> Document {
        use gdsii::{
            cell::GDSIICell,
            element::{GDSIIElement, GDSIISRef, GDSIIText},
        };
        let text = |text: &str, text_type| {
            GDSIIElement::Text(GDSIIText {
                text: text.into(),
                position: (0, 0),
                text_type,
                magnification: 1.0,
            })
        };
        let mut gds = GDSII::new();
        gds.library.cells.push(GDSIICell {
            name: "sub".into(),
            elements: vec![text("IN", 0)],
        });
        gds.library.cells.push(GDSIICell {
            name: "top".into(),
            elements: vec![
                text("VDD", 0),
                text("note", 63),
                GDSIIElement::SRef(GDSIISRef { cell: "sub".into(), position: (5, 5) }),
            ],
        });
        Document::new(gds, "test".into(), Id::unique("labelled_doc"))
    }

    #[test]
    fn labels_are_grouped_by_text_type_with_visibility() {
        let mut doc = labelled_doc();
        assert_eq!(doc.scene.cell, "top");
        fn texts(doc: &Document) -> Vec<&str> {
            (0..doc.scene.labels.len())
                .filter(|&i| doc.is_label_visible(i))
                .map(|i| doc.scene.labels[i].text.as_str())
                .collect()
        }
        fn group(doc: &Document, t: i16) -> Vec<&str> {
            doc.scene.label_groups[&t].iter().map(|&i| doc.scene.labels[i].text.as_str()).collect()
        }
        assert_eq!(group(&doc, 0), ["VDD", "IN"]);
        assert_eq!(group(&doc, 63), ["note"]);
        assert_eq!(texts(&doc), ["VDD", "note", "IN"]);

        // hide one label
        let vdd = doc.scene.labels.iter().position(|l| l.text == "VDD").unwrap();
        doc.labels_visible[vdd] = false;
        assert_eq!(texts(&doc), ["note", "IN"]);

        // hide a whole group: its labels go, the per-label flags are kept
        doc.label_styles.get_mut(&63).unwrap().visible = false;
        assert_eq!(texts(&doc), ["IN"]);
        doc.label_styles.get_mut(&63).unwrap().visible = true;
        assert_eq!(texts(&doc), ["note", "IN"]);

        // switching cell keeps group settings but resets per-label flags
        doc.label_styles.get_mut(&0).unwrap().color = Color32::RED;
        doc.set_cell("sub");
        assert_eq!(texts(&doc), ["IN"]);
        assert_eq!(doc.label_styles[&0].color, Color32::RED);
        assert!(!doc.label_styles.contains_key(&63), "no type-63 labels in sub");
        doc.set_cell("top");
        assert_eq!(texts(&doc), ["VDD", "note", "IN"]);
    }

    #[test]
    fn recent_files_newest_first_without_duplicates() {
        let mut recent = RecentFiles::default();
        for name in ["a.gds", "b.gds", "c.gds"] {
            recent.add(Path::new(name)); // don't exist: kept as given
        }
        recent.add(Path::new("a.gds")); // reopening moves it to the front
        assert_eq!(recent.paths(), [PathBuf::from("a.gds"), "c.gds".into(), "b.gds".into()]);

        for i in 0..20 {
            recent.add(&PathBuf::from(format!("f{i}.gds")));
        }
        assert_eq!(recent.paths().len(), RecentFiles::MAX);
        assert_eq!(recent.paths()[0], PathBuf::from("f19.gds"));

        recent.remove(Path::new("f19.gds"));
        assert_eq!(recent.paths()[0], PathBuf::from("f18.gds"));
        recent.clear();
        assert!(recent.paths().is_empty());
    }

    #[test]
    fn recent_files_are_stored_as_absolute_paths() {
        let mut recent = RecentFiles::default();
        recent.add(Path::new("testdata/AND2_X1.gds"));
        recent.add(Path::new("./testdata/../testdata/AND2_X1.gds")); // same file
        assert_eq!(recent.paths().len(), 1);
        assert!(recent.paths()[0].is_absolute());
        assert!(recent.paths()[0].ends_with("gds_viewer/testdata/AND2_X1.gds"));
    }

    #[test]
    fn recent_files_survive_save_and_load() {
        #[derive(Default)]
        struct MemoryStorage(std::collections::HashMap<String, String>);
        impl eframe::Storage for MemoryStorage {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.into(), value);
            }
            fn remove_string(&mut self, key: &str) {
                self.0.remove(key);
            }
            fn flush(&mut self) {}
        }

        let mut app = App::new(None, RecentFiles::default());
        app.recent.add(Path::new("first.gds"));
        app.recent.add(Path::new("second.gds"));
        let mut storage = MemoryStorage::default();
        eframe::App::save(&mut app, &mut storage);

        let loaded: RecentFiles = eframe::get_value(&storage, RecentFiles::STORAGE_KEY).unwrap();
        assert_eq!(loaded, app.recent);
        // nothing stored yet (first run): empty list, as main() does
        let empty: RecentFiles =
            eframe::get_value(&MemoryStorage::default(), RecentFiles::STORAGE_KEY).unwrap_or_default();
        assert!(empty.paths().is_empty());
    }

    #[test]
    fn opening_a_file_adds_it_to_recent() {
        let mut app = App::new(None, RecentFiles::default());
        app.open(Path::new("testdata/AND2_X1.gds"));
        assert_eq!(app.tabs.len(), 1, "{:?}", app.error);
        assert!(app.recent.paths()[0].ends_with("testdata/AND2_X1.gds"));

        // a recent file that no longer exists is dropped when opening it fails
        app.recent.add(Path::new("gone.gds"));
        app.open(Path::new("gone.gds"));
        assert!(app.error.is_some());
        assert!(!app.recent.paths().iter().any(|p| p.ends_with("gone.gds")));
    }

    #[test]
    fn an_open_file_is_not_opened_again() {
        let mut app = App::new(None, RecentFiles::default());
        app.open(Path::new("testdata/AND2_X1.gds"));
        app.open(Path::new("testdata/AND2_X2.gds"));
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.active, 1);

        // same file again, also through a different relative path: no new
        // tab, its existing tab becomes active
        app.open(Path::new("testdata/AND2_X1.gds"));
        app.open(Path::new("./testdata/../testdata/AND2_X1.gds"));
        assert_eq!(app.tabs.len(), 2, "{:?}", app.error);
        assert_eq!(app.active, 0);
        assert!(app.error.is_none());

        // once closed, it can be opened again
        let ctx = egui::Context::default();
        app.close_tab(0, &ctx);
        app.open(Path::new("testdata/AND2_X1.gds"));
        assert_eq!(app.tabs.len(), 2);
    }

    #[test]
    fn opening_several_files_gives_one_tab_each() {
        let mut app = App::new(None, RecentFiles::default());
        app.open_all(vec![
            "testdata/AND2_X1.gds".into(),
            "testdata/AND2_X2.gds".into(),
            "testdata/AND2_X1.gds".into(), // picked twice: still one tab
            "missing-1.gds".into(),
            "testdata/AND3_X1.gds".into(),
            "missing-2.gds".into(),
        ]);
        let names: Vec<_> = app.tabs.iter().map(|t| t.label().0).collect();
        assert_eq!(names, ["AND2_X1.gds", "AND2_X2.gds", "AND3_X1.gds"]);
        assert_eq!(app.active, 2, "the last opened file is shown");

        // both failures are reported together, not just the last one
        let error = app.error.as_deref().unwrap();
        assert!(error.contains("missing-1.gds") && error.contains("missing-2.gds"), "{error}");
    }

    #[test]
    fn new_tab_shows_start_screen_and_is_filled_by_the_next_open() {
        let mut app = App::new(None, RecentFiles::default());
        app.open(Path::new("testdata/AND2_X1.gds"));
        app.new_tab();
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.active, 1);
        assert!(matches!(app.tabs[1], Tab::Start { .. }));
        assert_eq!(app.tabs[1].label().0, "New Tab");

        // opening several files from the empty tab: the first fills it,
        // the rest get tabs of their own
        app.open_all(vec!["testdata/AND2_X2.gds".into(), "testdata/AND3_X1.gds".into()]);
        let labels: Vec<_> = app.tabs.iter().map(|t| t.label().0).collect();
        assert_eq!(labels, ["AND2_X1.gds", "AND2_X2.gds", "AND3_X1.gds"]);
        assert_eq!(app.active, 2);

        // a file already open from an empty tab: switch to it, keep the empty tab
        app.new_tab();
        app.open(Path::new("testdata/AND2_X1.gds"));
        assert_eq!(app.active, 0);
        assert!(matches!(app.tabs[3], Tab::Start { .. }));

        // empty tabs close like any other
        let ctx = egui::Context::default();
        app.close_tab(3, &ctx);
        assert_eq!(app.tabs.len(), 3);
        assert!(app.tabs.iter().all(|t| t.doc().is_some()));
    }

    #[test]
    fn empty_tab_ids_are_unique_too() {
        let mut app = App::new(None, RecentFiles::default());
        app.new_tab();
        app.new_tab();
        app.add_tab(GDSII::new(), "a".into()); // fills the active empty tab
        assert_eq!(app.tabs.len(), 2);
        assert_ne!(app.tabs[0].id(), app.tabs[1].id());
    }

    #[test]
    fn ctrl_tab_cycles_through_tabs_and_wraps() {
        let mut app = App::new(None, RecentFiles::default());
        app.cycle_tab(1); // no tabs: nothing happens
        assert_eq!(app.active, 0);

        let mut app = app_with_tabs(&["a", "b", "c"]);
        app.active = 0;
        app.cycle_tab(1);
        assert_eq!(app.active, 1);
        app.cycle_tab(1);
        app.cycle_tab(1); // past the last: back to the first
        assert_eq!(app.active, 0);
        app.cycle_tab(-1); // before the first: the last
        assert_eq!(app.active, 2);
    }

    fn doc(app: &App, index: usize) -> &Document {
        app.tabs[index].doc().unwrap()
    }

    #[test]
    fn lyp_palette_recolors_open_and_new_tabs() {
        let mut app = App::new(None, RecentFiles::default());
        app.open(Path::new("testdata/AND2_X1.gds"));
        let keys: Vec<LayerKey> = doc(&app, 0).styles.keys().copied().collect();
        assert!(keys.len() >= 2, "{keys:?}");
        let (named, other) = (keys[0], keys[1]);
        let builtin_other = doc(&app, 0).styles[&other].outline;

        let lyp = format!(
            r#"<layer-properties><properties>
                 <frame-color>#ff0000</frame-color><fill-color>#00ff00</fill-color>
                 <visible>false</visible><name>metal9</name>
                 <source>{}/{}@1</source>
               </properties></layer-properties>"#,
            named.layer, named.datatype
        );
        app.set_palette(Some(Arc::new(LayerPalette::parse(&lyp).unwrap())));

        let check = |d: &Document| {
            let s = &d.styles[&named];
            assert_eq!(s.name.as_deref(), Some("metal9"));
            assert_eq!(s.outline, Color32::from_rgb(255, 0, 0));
            assert_eq!(s.fill, fill_from(Color32::from_rgb(0, 255, 0)));
            assert!(!s.visible);
            // layers the file doesn't list keep the built-in colors
            assert_eq!(d.styles[&other].outline, builtin_other);
            assert_eq!(d.styles[&other].name, None);
        };
        check(doc(&app, 0));
        assert!(doc(&app, 0).layer_text(named).starts_with("metal9 ("));

        app.open(Path::new("testdata/AND2_X2.gds")); // opened after loading
        check(doc(&app, 1));

        // a bad file reports an error and keeps the loaded colors
        app.load_layer_properties(Path::new("missing.lyp"));
        assert!(app.error.as_deref().unwrap().contains("missing.lyp"));
        check(doc(&app, 0));

        app.set_palette(None);
        for i in 0..2 {
            let s = &doc(&app, i).styles[&named];
            assert_eq!(s.name, None);
            assert!(s.visible);
            assert_ne!(s.outline, Color32::from_rgb(255, 0, 0));
        }
    }

    #[test]
    fn label_size_follows_magnification_and_zoom() {
        // AND2_X1.gds: 1 db unit = 1e-4 user units (µm), pin labels MAG 0.2 µm
        // = 2000 db units tall.
        let user_unit = 1e-4;
        assert_eq!(label_size_px(0.2, user_unit, 0.01), 20.0); // 2000 × 0.01
        assert_eq!(label_size_px(0.1, user_unit, 0.01), 10.0); // half the MAG, half the size
        assert_eq!(label_size_px(0.2, user_unit, 0.02), 40.0); // zoom in 2×, twice as big
        // clamped when zoomed far out / in
        assert_eq!(label_size_px(0.2, user_unit, 0.0001), MIN_LABEL_PX);
        assert_eq!(label_size_px(0.2, user_unit, 100.0), MAX_LABEL_PX);
        // no usable size information: fixed default
        assert_eq!(label_size_px(0.0, user_unit, 0.01), LABEL_FONT_SIZE);
        assert_eq!(label_size_px(0.2, 0.0, 0.01), LABEL_FONT_SIZE);
    }

    #[test]
    fn bold_font_family_is_installed() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut widths = (0.0, 0.0);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            // An unregistered family would panic here.
            let width = |family| {
                ui.painter()
                    .layout_no_wrap("inv.gds".into(), egui::FontId::new(14.5, family), Color32::WHITE)
                    .size()
                    .x
            };
            widths = (width(egui::FontFamily::Proportional), width(bold_family()));
        });
        output.textures_delta.clear(); // no renderer here to upload the font atlas to
        assert!(widths.1 > widths.0, "bold text is wider: {widths:?}");
    }

    #[test]
    fn load_reports_errors_instead_of_panicking() {
        assert!(load(Path::new("testdata/inv.gds")).is_ok());
        assert!(load(Path::new("does-not-exist.gds")).is_err());

        // garbage bytes make the parser panic; load must turn that into Err
        let junk = std::env::temp_dir().join("gds_viewer_junk_test.gds");
        std::fs::write(&junk, [0x00, 0x08, 0xFF, 0xFF, 1, 2, 3, 4]).unwrap();
        let result = load(&junk);
        std::fs::remove_file(&junk).ok();
        assert!(result.is_err(), "junk file should not load");
    }
}
