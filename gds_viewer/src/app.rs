use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    sync::Arc,
};

use egui::{Color32, Id, Key, KeyboardShortcut, Mesh, Modifiers, Sense, Stroke, ecolor::Hsva};
use egui_file_dialog::FileDialog;

use gdsii::gds::{GDSII, GDSIIParser};

use crate::{
    camera::Camera,
    scene::{LayerKey, Scene, ShapeId, top_cells},
};

/// The eframe app: menu bar, file dialog, and one tab per open document.
pub struct App {
    docs: Vec<Document>,
    /// Index into `docs` of the tab being shown (meaningless while `docs` is empty).
    active: usize,
    /// Source of unique document ids; never reused, so a new tab can't pick up
    /// widget state left behind by a closed one.
    next_doc_id: u64,
    file_dialog: FileDialog,
    /// Shown in a popup until dismissed.
    error: Option<String>,
    /// Last title sent to the window, to only send it when it changes.
    title: String,
}

const OPEN_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const CLOSE_SHORTCUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::W);

impl App {
    /// `initial`: a file already loaded from the command line, with its name.
    pub fn new(initial: Option<(GDSII, String)>) -> Self {
        let start_dir = std::env::current_dir().unwrap_or_default();
        let mut app = Self {
            docs: vec![],
            active: 0,
            next_doc_id: 0,
            title: String::new(),
            file_dialog: FileDialog::new()
                .title("Open GDSII file")
                .initial_directory(start_dir)
                .add_file_filter_extensions("GDSII", vec!["gds", "gds2", "gdsii", "GDS"])
                .default_file_filter("GDSII"),
            error: None,
        };
        if let Some((gds, name)) = initial {
            app.add_tab(gds, name);
        }
        app
    }

    /// Opens `path` in a new tab and switches to it.
    fn open(&mut self, path: &Path) {
        match load(path) {
            Ok(gds) => self.add_tab(gds, path.display().to_string()),
            Err(e) => self.error = Some(format!("Cannot open {}:\n{e}", path.display())),
        }
    }

    fn add_tab(&mut self, gds: GDSII, name: String) {
        let id = Id::unique(("document", self.next_doc_id));
        self.next_doc_id += 1;
        self.docs.push(Document::new(gds, name, id));
        self.active = self.docs.len() - 1;
    }

    /// Closes tab `index`. Removing the `Document` from `docs` drops it, which
    /// frees the parsed GDSII, the scene geometry and the layer styles; the
    /// widget state egui kept for it is removed explicitly.
    fn close_tab(&mut self, index: usize, ctx: &egui::Context) {
        if index >= self.docs.len() {
            return;
        }
        let doc = self.docs.remove(index);
        doc.forget_ui_state(ctx);
        drop(doc);

        // Keep showing the same tab if it was after the closed one; if the
        // active tab itself was closed, show its right neighbour (or the new last).
        if index < self.active || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1);
        }
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut action = None;
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO; // tabs touch each other
                for (index, doc) in self.docs.iter().enumerate() {
                    let label = Path::new(&doc.file_name)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| doc.file_name.clone());
                    let active = index == self.active;
                    if let Some(a) = tab(ui, &label, &doc.file_name, active, doc.id) {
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
        let title = match self.docs.get(self.active) {
            Some(doc) => format!("GDS viewer — {}", doc.file_name),
            None => "GDS viewer".to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let open = egui::Button::new("Open…").shortcut_text(ui.ctx().format_shortcut(&OPEN_SHORTCUT));
                if ui.add(open).clicked() {
                    self.file_dialog.pick_file();
                }
                let close = egui::Button::new("Close tab")
                    .shortcut_text(ui.ctx().format_shortcut(&CLOSE_SHORTCUT));
                if ui.add_enabled(!self.docs.is_empty(), close).clicked() {
                    self.close_tab(self.active, ui.ctx());
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ui.input_mut(|i| i.consume_shortcut(&OPEN_SHORTCUT)) {
            self.file_dialog.pick_file();
        }
        if ui.input_mut(|i| i.consume_shortcut(&CLOSE_SHORTCUT)) {
            self.close_tab(self.active, &ctx);
        }

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        if !self.docs.is_empty() {
            egui::Panel::top("tabs")
                .exact_size(TAB_BAR_HEIGHT)
                .frame(egui::Frame::NONE.fill(ui.visuals().panel_fill))
                .show(ui, |ui| self.tab_bar(ui));
        }

        self.file_dialog.update(&ctx);
        if let Some(path) = self.file_dialog.take_picked() {
            self.open(&path);
        }
        self.error_popup(&ctx);
        self.update_title(&ctx);

        match self.docs.get_mut(self.active) {
            Some(doc) => doc.ui(ui),
            None => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.weak(format!(
                            "No file open — File → Open… ({})",
                            ctx.format_shortcut(&OPEN_SHORTCUT)
                        ));
                    });
                });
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
}

pub struct LayerStyle {
    pub fill: Color32,
    pub outline: Color32,
    pub visible: bool,
    /// One flag per polygon of the layer (parallel to `LayerGeometry::outlines`).
    pub shapes_visible: Vec<bool>,
}

impl LayerStyle {
    fn default_for(key: LayerKey, shape_count: usize) -> Self {
        let hue = (key.layer as f32 * 0.618_034 + key.datatype as f32 * 0.1).fract();
        let c: Color32 = Hsva::new(hue, 0.65, 0.95, 1.0).into();
        Self {
            fill: Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 80),
            outline: c,
            visible: true,
            shapes_visible: vec![true; shape_count],
        }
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
            file_name,
            styles: BTreeMap::new(),
            camera: None,
            cursor_world: None,
            selection: vec![],
            label_styles: BTreeMap::new(),
            labels_visible: vec![],
            top_cells,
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
                None => LayerStyle::default_for(*key, n),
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
                    let c = style.outline;
                    style.fill = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 80);
                }
                let shown = style.shapes_visible.iter().filter(|v| **v).count();
                let total = style.shapes_visible.len();
                ui.label(format!("{} / {}", key.layer, key.datatype));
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
                    ui.label(format!(
                        "selected: layer {} / {} · {n} vertices",
                        id.key.layer, id.key.datatype
                    ));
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
        let mut app = App::new(None);
        for name in names {
            app.add_tab(GDSII::new(), name.to_string());
        }
        app
    }

    fn names(app: &App) -> Vec<&str> {
        app.docs.iter().map(|d| d.file_name.as_str()).collect()
    }

    #[test]
    fn closing_tabs_keeps_a_sensible_active_tab() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b", "c", "d"]);
        assert_eq!(app.active, 3, "a new tab becomes active");

        app.active = 2; // "c"
        app.close_tab(0, &ctx); // close a tab before the active one
        assert_eq!(names(&app), ["b", "c", "d"]);
        assert_eq!(app.docs[app.active].file_name, "c", "still showing c");

        app.close_tab(app.active, &ctx); // close the active tab: its right neighbour
        assert_eq!(names(&app), ["b", "d"]);
        assert_eq!(app.docs[app.active].file_name, "d");

        app.close_tab(app.active, &ctx); // close the last tab while active
        assert_eq!(app.docs[app.active].file_name, "b");

        app.close_tab(7, &ctx); // out of range: ignored
        app.close_tab(0, &ctx);
        assert!(app.docs.is_empty());
        app.close_tab(0, &ctx); // nothing open: no panic
    }

    #[test]
    fn tab_ids_are_unique_and_never_reused() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b"]);
        let first = app.docs[0].id;
        app.close_tab(0, &ctx);
        app.add_tab(GDSII::new(), "c".into());
        assert!(app.docs.iter().all(|d| d.id != first));
        assert_ne!(app.docs[0].id, app.docs[1].id);
    }

    #[test]
    fn closing_a_tab_removes_its_egui_state() {
        let ctx = egui::Context::default();
        let mut app = app_with_tabs(&["a", "b"]);

        // Simulate widget state both tabs stored while shown.
        let mut ids = vec![];
        for doc in &mut app.docs {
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
