mod camera;
mod drc;
mod edits;
mod history;
mod labels;
mod mouse;
mod nets;
mod render;
mod selection;
mod tools;
mod visibility;

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use gds::{Boundary, EdgeRelation, Element, Library, Netlist, Rect};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Pixels, Point, Task, Window,
};

use crate::{
    canvas::{
        cell_view::nets::{HighlightedNet, NetSeed},
        expanded::Expanded,
        label_editor::LabelEdit,
    },
    drc::DrcStatus,
    editing::{
        action::HistoryEntry,
        placement::{Carried, Pointer},
        ruler::Ruler,
        stretch::{EdgeDrag, Grip},
        tool::{DrawMode, Tool},
    },
    rendering::{raster::LayoutImage, viewport::Viewport},
    theme::layers,
};

pub struct CellView {
    library: Entity<Library>,
    current_cell: String,
    expanded: Expanded,

    viewport: Rc<Cell<Option<Viewport>>>,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    layout_image: Rc<RefCell<LayoutImage>>,
    label_areas: Rc<RefCell<Vec<(usize, Bounds<Pixels>)>>>,
    selected: HashSet<usize>,
    hovered: Option<usize>,
    grip: Option<Grip>,
    edge_drag: Option<EdgeDrag>,
    area_drag: Option<(gds::Point, gds::Point)>,
    hidden_layers: HashSet<i16>,
    show_labels: bool,
    active_layer: Option<i16>,
    highlighted_layers: HashSet<i16>,
    pointer: Entity<Pointer>,
    move_anchor: Option<gds::Point>,
    carried: Option<Carried>,
    clipboard: Vec<Element>,
    label_edit: Option<LabelEdit>,
    draw_anchor: Option<gds::Point>,
    ruler_anchor: Option<gds::Point>,
    rulers: Vec<Ruler>,
    focus_handle: FocusHandle,
    history: Vec<HistoryEntry>,
    undone: Vec<HistoryEntry>,
    extents: Rect,
    drc: DrcStatus,
    live_drc: bool,
    refresh: Option<Task<()>>,
    hidden_rules: HashSet<String>,
    show_violations: bool,
    violations_lit: bool,
    focused_violation: Option<(usize, EdgeRelation)>,
    netlist: Option<Arc<Netlist>>,
    netlist_task: Option<Task<()>>,
    net_seed: Option<NetSeed>,
    highlighted_net: Option<HighlightedNet>,
    focused_channel: Option<Boundary>,
    blink: Option<Task<()>>,

    start_mouse: Option<Point<Pixels>>,
    press_position: Option<Point<Pixels>>,
    panning: bool,
    skip_click: bool,
    current_tool: Tool,
    draw_mode: DrawMode,

    path: PathBuf,
    modified: bool,
}

impl CellView {
    pub fn new(library: Entity<Library>, path: PathBuf, cx: &mut Context<Self>) -> Self {
        cx.observe(&library, |this, library, cx| {
            this.expanded = Expanded::new(library.read(cx), &this.current_cell);
            this.find_nets(cx);
            if this.live_drc {
                this.refresh_drc(cx);
            } else {
                this.drc.invalidate();
            }
            this.grip = None;
            this.edge_drag = None;
            cx.notify();
        })
        .detach();
        let current_cell = library.read(cx).top_cell().unwrap().name.clone();
        let expanded = Expanded::new(library.read(cx), &current_cell);
        let extents = library.read(cx).cell_extents(&current_cell);
        let mut view = Self {
            library,
            current_cell,
            expanded,
            viewport: Rc::new(Cell::new(None)),
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            layout_image: Rc::default(),
            label_areas: Rc::default(),
            selected: HashSet::new(),
            hovered: None,
            grip: None,
            edge_drag: None,
            area_drag: None,
            hidden_layers: HashSet::from(layers::HIDDEN_BY_DEFAULT),
            show_labels: true,
            active_layer: None,
            highlighted_layers: HashSet::new(),
            pointer: cx.new(|_| Pointer::default()),
            move_anchor: None,
            carried: None,
            clipboard: vec![],
            label_edit: None,
            draw_anchor: None,
            ruler_anchor: None,
            rulers: vec![],
            focus_handle: cx.focus_handle(),
            history: vec![],
            undone: vec![],
            extents,
            drc: DrcStatus::NotRun,
            live_drc: true,
            refresh: None,
            hidden_rules: HashSet::new(),
            show_violations: true,
            violations_lit: true,
            focused_violation: None,
            netlist: None,
            netlist_task: None,
            net_seed: None,
            highlighted_net: None,
            focused_channel: None,
            blink: None,
            start_mouse: None,
            press_position: None,
            panning: false,
            skip_click: false,
            current_tool: Tool::Select,
            draw_mode: DrawMode::Draw,
            path,
            modified: false,
        };
        view.find_nets(cx);
        view
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus_handle.clone()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    pub fn current_cell(&self) -> &str {
        &self.current_cell
    }

    pub fn set_current_cell(&mut self, name: &str, cx: &mut Context<Self>) {
        if name == self.current_cell || self.library.read(cx).cell(name).is_none() {
            return;
        }
        self.show_cell(name, cx);
    }

    fn show_cell(&mut self, name: &str, cx: &mut Context<Self>) {
        self.finish_label(cx);
        self.current_cell = name.to_string();
        self.expanded = Expanded::new(self.library.read(cx), name);
        self.extents = self.library.read(cx).cell_extents(name);
        self.viewport.set(None);
        self.selected.clear();
        self.highlighted_layers.clear();
        self.drc = DrcStatus::NotRun;
        self.focused_violation = None;
        self.focused_channel = None;
        self.net_seed = None;
        self.highlighted_net = None;
        self.netlist = None;
        self.find_nets(cx);
        self.refresh = None;
        self.hovered = None;
        self.grip = None;
        self.edge_drag = None;
        self.area_drag = None;
        self.set_pointer(None, cx);
        self.move_anchor = None;
        self.carried = None;
        self.draw_anchor = None;
        self.ruler_anchor = None;
        self.rulers.clear();
        for entries in [&mut self.history, &mut self.undone] {
            entries.retain(|entry| matches!(entry, HistoryEntry::Edit { .. }));
        }
        self.cancel_press();
        cx.notify();
    }

    pub fn open(&mut self, library: Library, path: PathBuf, cx: &mut Context<Self>) {
        let Some(name) = library.top_cell().map(|cell| cell.name.clone()) else {
            return;
        };
        self.label_edit = None;
        if library.db_unit != self.db_unit(cx) {
            self.clipboard.clear();
        }
        self.library.update(cx, |current, cx| {
            *current = library;
            cx.notify();
        });
        self.show_cell(&name, cx);
        self.history.clear();
        self.undone.clear();
        self.active_layer = None;
        self.hidden_layers = HashSet::from(layers::HIDDEN_BY_DEFAULT);
        self.path = path;
        self.modified = false;
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn get_cell<'a>(&self, cx: &'a App) -> &'a gds::Cell {
        self.library.read(cx).cell(&self.current_cell).unwrap()
    }

    pub fn expanded_cell(&self) -> &Arc<gds::Cell> {
        &self.expanded.cell
    }

    pub fn pointer(&self) -> &Entity<Pointer> {
        &self.pointer
    }

    fn set_pointer(&self, position: Option<gds::Point>, cx: &mut Context<Self>) {
        self.pointer.update(cx, |pointer, cx| {
            if pointer.position != position {
                pointer.position = position;
                cx.notify();
            }
        });
    }

    pub fn db_unit(&self, cx: &App) -> f64 {
        self.library.read(cx).db_unit
    }

    pub fn save_to(&mut self, path: PathBuf, cx: &mut Context<Self>) -> io::Result<()> {
        self.finish_label(cx);
        gds::write_file(&path, self.library.read(cx))?;
        self.path = path;
        self.modified = false;
        cx.notify();
        Ok(())
    }
}
