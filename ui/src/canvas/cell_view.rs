use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashSet},
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gds::{Boundary, EdgeRelation, Element, Library, Netlist, Rect, Replacement, RuleFile, Turn};
use gpui_kit::{
    App, AppContext, Bounds, ClickEvent, Context, CursorStyle, Entity, FocusHandle,
    HoverListenerMode, InteractiveElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollEvent,
    StatefulInteractiveElement, Styled, Task, Window, canvas, div,
    prelude::{FluentBuilder, IntoElement},
    px,
};

use crate::{
    canvas::{expanded::Expanded, label_editor::LabelEdit, zoom_controls::zoom_controls},
    drc::{DrcStatus, RULES_PATH},
    editing::{
        action::{Action, HistoryEntry},
        placement::{Carried, Edit, Placement, Pointer, Preview, opposite_corner},
        ruler::{self, Ruler, Snap},
        stretch::{EdgeDrag, Grip},
        tool::{DrawMode, Tool},
    },
    rendering::{
        grid, labels,
        painter::{self, Overlay},
        raster::LayoutImage,
        viewport::Viewport,
    },
    theme::layers,
    units::MICRONS_PER_METER,
};

const BLINK_INTERVAL: Duration = Duration::from_millis(500);
const DRAG_THRESHOLD: f32 = 6.0;
const ZOOM_BUTTON_FACTOR: f32 = 1.25;
const VIOLATION_CONTEXT_MICRONS: f64 = 1.;

struct NetSeed {
    point: gds::Point,
    layer: Option<i16>,
}

struct HighlightedNet {
    net: usize,
    shapes: Arc<Vec<Boundary>>,
    labels: Arc<HashSet<usize>>,
}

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

    fn record(&mut self, action: Action) {
        self.modified = true;
        self.history.push(HistoryEntry::Edit {
            cell: self.current_cell.clone(),
            action,
        });
        self.undone.clear();
    }

    fn change_rulers(&mut self, rulers: Vec<Ruler>) {
        let previous = std::mem::replace(&mut self.rulers, rulers);
        self.history.push(HistoryEntry::Rulers(previous));
        self.undone.clear();
    }

    pub fn get_cell<'a>(&self, cx: &'a App) -> &'a gds::Cell {
        self.library.read(cx).cell(&self.current_cell).unwrap()
    }

    pub fn expanded_cell(&self) -> &Arc<gds::Cell> {
        &self.expanded.cell
    }

    pub fn is_layer_visible(&self, layer: i16) -> bool {
        !self.hidden_layers.contains(&layer)
    }

    pub fn active_layer(&self) -> Option<i16> {
        self.active_layer
    }

    pub fn is_layer_active(&self, layer: i16) -> bool {
        self.active_layer == Some(layer)
    }

    pub fn set_active_layer(&mut self, layer: i16, cx: &mut Context<Self>) {
        self.active_layer = Some(layer);
        cx.notify();
    }

    pub fn is_layer_highlighted(&self, layer: i16) -> bool {
        self.highlighted_layers.contains(&layer)
    }

    pub fn toggle_layer_highlight(&mut self, layer: i16, cx: &mut Context<Self>) {
        if !self.highlighted_layers.remove(&layer) {
            self.highlighted_layers.insert(layer);
        }
        cx.notify();
    }

    pub fn toggle_layer(&mut self, layer: i16, cx: &mut Context<Self>) {
        if !self.hidden_layers.remove(&layer) {
            self.hidden_layers.insert(layer);
            self.deselect_layer(layer, cx);
        }
        cx.notify();
    }

    pub fn all_layers_visible(&self) -> bool {
        self.expanded
            .cell
            .layers()
            .into_iter()
            .filter(|layer| !layers::HIDDEN_BY_DEFAULT.contains(layer))
            .all(|layer| self.is_layer_visible(layer))
    }

    pub fn toggle_all_layers(&mut self, cx: &mut Context<Self>) {
        if self.all_layers_visible() {
            let layers = self.expanded.cell.layers();
            self.hidden_layers.extend(layers);
            self.selected.clear();
            self.hovered = None;
            self.grip = None;
            self.move_anchor = None;
        } else {
            self.hidden_layers = HashSet::from(layers::HIDDEN_BY_DEFAULT);
        }
        cx.notify();
    }

    pub fn labels_visible(&self) -> bool {
        self.show_labels
    }

    pub fn toggle_labels(&mut self, cx: &mut Context<Self>) {
        self.show_labels = !self.show_labels;
        if !self.show_labels {
            let elements = &self
                .library
                .read(cx)
                .cell(&self.current_cell)
                .unwrap()
                .elements;
            self.selected
                .retain(|&i| !matches!(elements.get(i), Some(Element::Text(_))));
            self.hovered = None;
        }
        cx.notify();
    }

    fn deselect_layer(&mut self, layer: i16, cx: &App) {
        let mut selected = std::mem::take(&mut self.selected);
        let elements = &self.get_cell(cx).elements;
        selected.retain(|&i| elements[i].layer() != Some(layer));
        self.selected = selected;
        self.hovered = None;
        self.grip = None;
        if self.selected.is_empty() {
            self.move_anchor = None;
        }
    }

    fn label_at(&self, cx: &App, position: Point<Pixels>) -> Option<usize> {
        let elements = &self.get_cell(cx).elements;
        self.label_areas
            .borrow()
            .iter()
            .rev()
            .filter(|(_, area)| area.contains(&position))
            .map(|&(index, _)| index)
            .find(|&index| matches!(elements.get(index), Some(Element::Text(_))))
    }

    fn element_at(&self, cx: &App, position: Point<Pixels>) -> Option<usize> {
        self.label_at(cx, position).or_else(|| {
            let point = self.viewport.get()?.screen_to_cell(position);
            self.visible_boundary_at(cx, point)
        })
    }

    fn visible_boundary_at(&self, cx: &App, point: gds::Point) -> Option<usize> {
        self.get_cell(cx)
            .smallest_boundary_at(point, |boundary| self.is_layer_visible(boundary.layer))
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

    pub fn is_placing(&self) -> bool {
        self.draw_anchor.is_some()
            || self.move_anchor.is_some()
            || self.carried.is_some()
            || self.ruler_anchor.is_some()
            || self.stretching().is_some()
            || self.area_drag.is_some()
    }

    pub fn follows_pointer(&self) -> bool {
        self.is_placing() || self.current_tool == Tool::Ruler
    }

    fn stretching(&self) -> Option<&EdgeDrag> {
        self.edge_drag.as_ref().filter(|drag| drag.started)
    }

    fn placement(&self, cx: &App) -> Option<Placement> {
        if let Some(drag) = self.stretching() {
            let Grip { index, side } = drag.grip;
            let Element::Boundary(boundary) = self.get_cell(cx).elements.get(index)? else {
                return None;
            };
            return Some(Placement::Stretch {
                boundary: boundary.clone(),
                side,
                position: drag.position(grid::snap_step(self.db_unit(cx)))?,
            });
        }
        if let Some(anchor) = self.move_anchor {
            return Some(Placement::Move(Carried {
                elements: self.selected_elements(cx),
                anchor,
            }));
        }
        if let Some(carried) = &self.carried {
            return Some(Placement::Move(carried.clone()));
        }
        let (anchor, layer) = self.draw_anchor.zip(self.active_layer)?;
        Some(Placement::Draw {
            mode: self.draw_mode,
            layer,
            anchor,
        })
    }

    pub fn pending_edit(&self) -> Edit {
        if self.draw_anchor.is_some() {
            Edit::Draw(self.draw_mode)
        } else {
            Edit::Replace(self.lifted().into_iter().collect())
        }
    }

    pub fn preview(&self, cx: &App) -> Option<Preview> {
        Some(Preview {
            placement: self.placement(cx)?,
            viewport: self.viewport.clone(),
            highlighted_layers: self.highlighted_layers.clone(),
            snap_step: grid::snap_step(self.db_unit(cx)),
        })
    }

    pub fn selected_element<'a>(&self, cx: &'a App) -> Option<(usize, &'a Element)> {
        if self.selected.len() != 1 {
            return None;
        }
        let index = *self.selected.iter().next()?;
        Some((index, self.get_cell(cx).elements.get(index)?))
    }

    pub fn selected_elements(&self, cx: &App) -> Vec<Element> {
        self.get_cell(cx)
            .shapes_and_labels(self.selected.iter().copied())
            .1
    }

    pub fn selected(&self) -> &HashSet<usize> {
        &self.selected
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    pub fn db_unit(&self, cx: &App) -> f64 {
        self.library.read(cx).db_unit
    }

    pub fn zoom_percent(&self) -> f32 {
        self.viewport.get().map_or(100., |vp| vp.zoom_percent())
    }

    pub fn tool(&self) -> Tool {
        self.current_tool
    }

    pub fn set_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.finish_label(cx);
        self.current_tool = tool;
        self.hovered = None;
        self.grip = None;
        self.edge_drag = None;
        self.area_drag = None;
        self.move_anchor = None;
        self.carried = None;
        self.draw_anchor = None;
        self.ruler_anchor = None;
        println!("Selecting tool: {:?}", tool);
        cx.notify();
    }

    pub fn draw_mode(&self) -> DrawMode {
        self.draw_mode
    }

    pub fn draw_with(&mut self, mode: DrawMode, cx: &mut Context<Self>) {
        self.draw_mode = mode;
        self.set_tool(Tool::Draw, cx);
    }

    pub fn delete_polygon(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() || self.selected.is_empty() {
            return;
        }
        self.carried = None;
        self.move_anchor = None;
        let indices: Vec<usize> = self.selected.drain().collect();
        self.replace_shapes(cx, |cell| {
            Some(cell.replace(indices, Vec::<Element>::new()))
        });
    }

    pub fn copy_to_clipboard(&mut self, cx: &App) {
        if !self.selected.is_empty() {
            self.clipboard = self.selected_elements(cx);
        }
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        self.copy_to_clipboard(cx);
        self.paste(cx);
    }

    pub fn paste(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let Some(carried) = Carried::by_the_middle(self.clipboard.clone()) else {
            return;
        };
        for layer in carried.elements.iter().filter_map(Element::layer) {
            self.hidden_layers.remove(&layer);
        }
        self.cancel_edge_drag();
        self.cancel_area_drag();
        self.carried = Some(carried);
        self.move_anchor = None;
        self.draw_anchor = None;
        self.ruler_anchor = None;
        self.hovered = None;
        self.grip = None;
        cx.notify();
    }

    fn place_carried(
        &mut self,
        cx: &mut Context<Self>,
        carried: Carried,
        position: gds::Point,
        step: i64,
    ) {
        cx.notify();
        let copies = carried.moved(position, step);
        let existing = &self.get_cell(cx).elements;
        if copies.iter().all(|copy| existing.contains(copy)) {
            return;
        }
        self.selected.clear();
        self.replace_shapes(cx, |cell| Some(cell.replace(vec![], copies)));
    }

    pub fn merge_selection(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let selected = self.selected.clone();
        self.replace_shapes(cx, |cell| cell.merge_boundaries(selected));
    }

    pub fn turn_selection(&mut self, turn: Turn, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let selected = self.selected.clone();
        let step = grid::snap_step(self.db_unit(cx)) as i32;
        self.replace_shapes(cx, |cell| cell.turn(selected, turn, step));
    }

    pub fn move_selection_to_layer(&mut self, layer: i16, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        self.hidden_layers.remove(&layer);
        let selected = self.selected.clone();
        self.replace_shapes(cx, |cell| cell.change_layer(selected, layer));
        cx.notify();
    }

    pub fn selected_layers(&self, cx: &App) -> BTreeSet<i16> {
        self.selected_elements(cx)
            .iter()
            .filter_map(Element::layer)
            .collect()
    }

    fn move_elements(&mut self, cx: &mut Context<Self>, indices: Vec<usize>, offset: gds::Point) {
        if offset == gds::Point::default() || indices.is_empty() {
            return;
        }
        let action = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            cx.notify();
            Some(Action::Move { indices, offset }.apply(cell))
        });
        if let Some(action) = action {
            self.record(action);
        }
        cx.notify();
    }

    pub fn set_position(&mut self, x: Option<i32>, y: Option<i32>, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let step = grid::snap_step(self.db_unit(cx));
        let Some((index, element)) = self.selected_element(cx) else {
            return;
        };
        let Some(Rect { min, .. }) = Rect::around(element.points().iter().copied()) else {
            return;
        };
        let typed = grid::snap(gds::Point::new(x.unwrap_or(0), y.unwrap_or(0)), step);
        let along = |typed: i32, is_typed: bool, from: i32| {
            if is_typed {
                typed.checked_sub(from)
            } else {
                Some(0)
            }
        };
        let offset = along(typed.x, x.is_some(), min.x)
            .zip(along(typed.y, y.is_some(), min.y))
            .map(|(x, y)| gds::Point::new(x, y))
            .filter(|offset| {
                element.points().iter().all(|p| {
                    p.x.checked_add(offset.x).is_some() && p.y.checked_add(offset.y).is_some()
                })
            });
        if let Some(offset) = offset {
            self.move_elements(cx, vec![index], offset);
        }
    }

    pub fn set_size(&mut self, width: Option<i32>, height: Option<i32>, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let step = grid::snap_step(self.db_unit(cx));
        let Some((index, element)) = self.selected_element(cx) else {
            return;
        };
        let Some(Rect { min, max }) = Rect::around(element.points().iter().copied()) else {
            return;
        };
        let typed = |length: i32| grid::snap(gds::Point::new(length, 0), step).x;
        let width = width.map_or(max.x.saturating_sub(min.x), typed);
        let height = height.map_or(max.y.saturating_sub(min.y), typed);
        self.replace_shapes(cx, |cell| cell.resize(index, width, height));
    }

    pub fn rename_selected(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if self.is_locked() || name.is_empty() {
            return;
        }
        if let Some((index, _)) = self.selected_element(cx) {
            self.replace_shapes(cx, |cell| cell.rename_label(index, name));
        }
    }

    pub fn label_edit(&self) -> Option<&LabelEdit> {
        self.label_edit.as_ref()
    }

    pub fn type_label(&mut self, text: &str) {
        if let Some(edit) = &mut self.label_edit {
            edit.text = text.to_string();
        }
    }

    pub fn cancel_label(&mut self, cx: &mut Context<Self>) -> bool {
        let editing = self.label_edit.take().is_some();
        if editing {
            cx.notify();
        }
        editing
    }

    pub fn finish_label(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.label_edit.take() else {
            return;
        };
        cx.notify();
        let name = edit.text.trim().to_string();
        if self.is_locked() || name.is_empty() {
            return;
        }
        self.selected.clear();
        self.replace_shapes(cx, |cell| match edit.target {
            Some(index) => cell.rename_label(index, &name),
            None => {
                let label = labels::new_label(cell, edit.layer, name, edit.position);
                Some(cell.replace(vec![], vec![label]))
            }
        });
    }

    fn edit_label(&mut self, cx: &mut Context<Self>, index: usize) {
        if self.is_locked() {
            return;
        }
        let Some(Element::Text(label)) = self.get_cell(cx).elements.get(index) else {
            return;
        };
        self.label_edit = Some(LabelEdit {
            target: Some(index),
            layer: label.layer,
            position: label.position,
            text: label.text.clone(),
        });
        self.selected = HashSet::from([index]);
        cx.notify();
    }

    fn label_click(
        &mut self,
        cx: &mut Context<Self>,
        position: Point<Pixels>,
        point: gds::Point,
        step: i64,
    ) {
        if let Some(index) = self.label_at(cx, position) {
            return self.edit_label(cx, index);
        }
        let layer_below = || {
            let index = self.visible_boundary_at(cx, point)?;
            self.get_cell(cx).elements[index].layer()
        };
        let Some(layer) = self.active_layer.or_else(layer_below) else {
            return;
        };
        self.hidden_layers.remove(&layer);
        self.show_labels = true;
        self.selected.clear();
        self.label_edit = Some(LabelEdit {
            target: None,
            layer,
            position: grid::snap(point, step),
            text: String::new(),
        });
        cx.notify();
    }

    fn replace_shapes(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut gds::Cell) -> Option<Replacement>,
    ) {
        let edited = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            let replacement = edit(cell)?;
            cx.notify();
            Some((replacement, cell.elements.len()))
        });
        let Some((replacement, count)) = edited else {
            return;
        };
        let mut removed = replacement.indices.clone();
        removed.sort_unstable();
        self.hovered = None;
        self.selected = self
            .selected
            .iter()
            .filter_map(|i| Some(i - removed.binary_search(i).err()?))
            .chain(count - replacement.added..count)
            .collect();
        self.record(Action::Restore(replacement));
        cx.notify();
    }

    pub fn move_around(&mut self, cx: &mut Context<Self>, event: &MouseMoveEvent) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };

        if !self.panning {
            let Some(press) = self.press_position else {
                return;
            };
            if !is_drag(press, event.position) {
                return;
            }
            self.panning = true;
            self.start_mouse = Some(press);
        }

        let last = self
            .start_mouse
            .replace(event.position)
            .unwrap_or(event.position);

        vp.off_x += (event.position.x - last.x).as_f32();
        vp.off_y += (event.position.y - last.y).as_f32();
        self.viewport.set(Some(vp));
        cx.notify();
    }

    fn grip_at(&self, cx: &App, position: Point<Pixels>) -> Option<Grip> {
        if self.current_tool != Tool::Select || self.is_locked() || self.carried.is_some() {
            return None;
        }
        let viewport = self.viewport.get()?;
        let elements = &self.get_cell(cx).elements;
        let selected = self
            .selected
            .iter()
            .filter_map(|&index| match elements.get(index)? {
                Element::Boundary(boundary) => Some((index, boundary)),
                _ => None,
            });
        Grip::nearest(selected, viewport.screen_to_cell(position), viewport.scale)
    }

    fn press(&mut self, cx: &App, position: Point<Pixels>) {
        self.press_position = Some(position);
        self.start_mouse = None;
        self.panning = false;
        self.skip_click = false;
        self.edge_drag = self
            .grip_at(cx, position)
            .zip(self.viewport.get())
            .map(|(grip, vp)| EdgeDrag::new(grip, vp.screen_to_cell(position), position));
    }

    fn drag_edge(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let Some((drag, viewport)) = self.edge_drag.as_mut().zip(self.viewport.get()) else {
            return;
        };
        drag.mouse = viewport.screen_to_cell(position);
        if !drag.started && is_drag(drag.press_position, position) {
            drag.started = true;
            self.grip = None;
            self.hovered = None;
            cx.notify();
        }
    }

    fn drag_area(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let Some((press, viewport)) = self.press_position.zip(self.viewport.get()) else {
            return;
        };
        let end = viewport.screen_to_cell(position);
        if let Some(area) = &mut self.area_drag {
            area.1 = end;
        } else if is_drag(press, position) {
            self.area_drag = Some((viewport.screen_to_cell(press), end));
            self.hovered = None;
            cx.notify();
        }
    }

    pub fn selection_area(&self) -> Option<Rect> {
        let (a, b) = self.area_drag?;
        Some(Rect {
            min: gds::Point::new(a.x.min(b.x), a.y.min(b.y)),
            max: gds::Point::new(a.x.max(b.x), a.y.max(b.y)),
        })
    }

    fn cancel_area_drag(&mut self) -> bool {
        if self.area_drag.take().is_none() {
            return false;
        }
        self.cancel_press();
        self.skip_click = true;
        true
    }

    fn finish_area_drag(&mut self, cx: &mut Context<Self>, add: bool) {
        let area = self.selection_area();
        if !self.cancel_area_drag() {
            return;
        }
        let found: Vec<usize> = area
            .iter()
            .flat_map(|area| self.get_cell(cx).shapes_and_labels_inside(area))
            .filter(|(_, element)| self.show_labels || !matches!(element, Element::Text(_)))
            .filter(|(_, element)| element.layer().is_some_and(|l| self.is_layer_visible(l)))
            .map(|(index, _)| index)
            .collect();
        if !add {
            self.selected.clear();
        }
        self.selected.extend(found);
        cx.notify();
    }

    fn finish_drag(&mut self, cx: &mut Context<Self>, shift: bool) {
        self.finish_edge_drag(cx);
        self.finish_area_drag(cx, shift);
    }

    fn cancel_edge_drag(&mut self) -> Option<EdgeDrag> {
        let drag = self.edge_drag.take().filter(|drag| drag.started)?;
        self.cancel_press();
        self.skip_click = true;
        Some(drag)
    }

    fn finish_edge_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.cancel_edge_drag() else {
            return;
        };
        cx.notify();
        let step = grid::snap_step(self.db_unit(cx));
        let Some(position) = drag.position(step) else {
            return;
        };
        let Grip { index, side } = drag.grip;
        self.replace_shapes(cx, |cell| cell.stretch(index, &side, position, step as i32));
    }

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

    fn refresh_drc(&mut self, cx: &mut Context<Self>) {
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

    fn find_nets(&mut self, cx: &mut Context<Self>) {
        let cell = self.expanded.cell.clone();
        let own_elements = self
            .library
            .read(cx)
            .cell(&self.current_cell)
            .map_or(0, |cell| cell.elements.len());
        let netlist = cx.background_spawn(async move {
            let rules = RuleFile::read(RULES_PATH)?;
            io::Result::Ok(Netlist::new(&rules, &cell, own_elements))
        });
        self.netlist_task = Some(cx.spawn(async move |this, cx| {
            let netlist = netlist.await;
            let _ = this.update(cx, |this, cx| {
                match netlist {
                    Ok(netlist) => this.netlist = Some(Arc::new(netlist)),
                    Err(error) => eprintln!("Could not read {RULES_PATH}: {error}"),
                }
                this.highlight_seed();
                cx.notify();
            });
        }));
    }

    pub fn netlist(&self) -> Option<&Arc<Netlist>> {
        self.netlist.as_ref()
    }

    pub fn highlighted_net(&self) -> Option<(&str, usize)> {
        let net = self.highlighted_net.as_ref()?.net;
        Some((self.netlist.as_ref()?.names.get(net)?, net))
    }

    fn highlight_seed(&mut self) {
        self.highlighted_net =
            self.net_seed
                .as_ref()
                .zip(self.netlist.as_ref())
                .and_then(|(seed, netlist)| {
                    let accepts = |layer| seed.layer.is_none_or(|seed| seed == layer);
                    let &(net, _) = netlist.nets_at(seed.point, accepts).first()?;
                    let shapes = Arc::new(netlist.shapes_of(net).cloned().collect());
                    let elements = self.expanded.cell.elements.iter().enumerate();
                    let labels = elements
                    .filter(|(_, element)| {
                        matches!(element, Element::Text(text) if netlist.has_label(net, text))
                    })
                    .map(|(index, _)| index)
                    .collect();
                    Some(HighlightedNet {
                        net,
                        shapes,
                        labels: Arc::new(labels),
                    })
                });
    }

    fn net_click(&mut self, cx: &mut Context<Self>, point: gds::Point) {
        let nets = self.netlist.as_ref().map_or(vec![], |netlist| {
            netlist.nets_at(point, |layer| self.is_layer_visible(layer))
        });
        let current = self.highlighted_net.as_ref().map(|current| current.net);
        let next = nets
            .iter()
            .position(|&(net, _)| Some(net) == current)
            .map_or(0, |position| (position + 1) % nets.len());
        self.net_seed = match nets.get(next) {
            Some(&(_, layer)) => Some(NetSeed {
                point,
                layer: Some(layer),
            }),
            None => self
                .netlist
                .is_none()
                .then_some(NetSeed { point, layer: None }),
        };
        self.highlight_seed();
        cx.notify();
    }

    pub fn focused_transistor(&self) -> Option<usize> {
        let channel = self.focused_channel.as_ref()?;
        let transistors = &self.netlist.as_ref()?.transistors;
        transistors.iter().position(|t| t.channel == *channel)
    }

    pub fn focus_transistor(&mut self, index: usize, cx: &mut Context<Self>) {
        let transistor = self
            .netlist
            .as_ref()
            .and_then(|netlist| netlist.transistors.get(index));
        let Some(channel) = transistor.map(|transistor| transistor.channel.clone()) else {
            return;
        };
        if let Some(area) = Rect::around(channel.coordinates.iter().copied()) {
            self.look_at(cx, &area);
        }
        self.focused_channel = Some(channel);
        self.focused_violation = None;
        cx.notify();
    }

    fn look_at(&self, cx: &App, area: &Rect) {
        let context = VIOLATION_CONTEXT_MICRONS / (self.db_unit(cx) * MICRONS_PER_METER);
        if let Some(mut vp) = self.viewport.get() {
            vp.look_at(self.canvas_bounds.get(), area, context as f32);
            self.viewport.set(Some(vp));
        }
    }

    fn focused_area(&self) -> Option<Rect> {
        if let Some((_, violation)) = self.focused_violation().and(self.focused_violation) {
            return Rect::around(violation.region());
        }
        self.focused_transistor()?;
        Rect::around(self.focused_channel.as_ref()?.coordinates.iter().copied())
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

    pub fn save_to(&mut self, path: PathBuf, cx: &mut Context<Self>) -> io::Result<()> {
        self.finish_label(cx);
        gds::write_file(&path, self.library.read(cx))?;
        self.path = path;
        self.modified = false;
        cx.notify();
        Ok(())
    }

    pub fn fit_to_screen(&mut self, cx: &mut Context<Self>) {
        self.extents = self.library.read(cx).cell_extents(&self.current_cell);
        self.viewport.set(None);
        cx.notify();
    }

    pub fn zoom(&mut self, cx: &mut Context<Self>, event: &ScrollEvent) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };
        let dy = event.delta.pixel_delta(px(20.)).y.as_f32();
        vp.zoom_at(event.position, (dy * 0.002).exp());
        self.viewport.set(Some(vp));
        cx.notify();
    }

    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom_centered(cx, ZOOM_BUTTON_FACTOR);
    }

    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom_centered(cx, 1. / ZOOM_BUTTON_FACTOR);
    }

    fn zoom_centered(&mut self, cx: &mut Context<Self>, factor: f32) {
        let Some(mut vp) = self.viewport.get() else {
            return;
        };
        vp.zoom_at(self.canvas_bounds.get().center(), factor);
        self.viewport.set(Some(vp));
        cx.notify();
    }

    fn start_pan(&mut self, position: Point<Pixels>) {
        self.press_position = Some(position);
        self.start_mouse = Some(position);
        self.panning = true;
    }

    pub fn cancel_press(&mut self) {
        self.press_position = None;
        self.start_mouse = None;
        self.panning = false;
    }

    pub fn handle_click(
        &mut self,
        cx: &mut Context<Self>,
        event: &ClickEvent,
        window: &mut Window,
    ) {
        window.focus(&self.focus_handle, cx);
        if self.label_edit.is_some() {
            self.finish_label(cx);
            return;
        }
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        let position = viewport.screen_to_cell(event.position());
        let step = grid::snap_step(self.db_unit(cx));
        if let Some(carried) = self.carried.take() {
            self.place_carried(cx, carried, position, step);
            return;
        }
        let clicked = self.element_at(cx, event.position());
        match self.current_tool {
            Tool::Move | Tool::Draw | Tool::Label if self.is_locked() => return,
            Tool::Move => {
                self.move_click(cx, clicked, position, step, event.modifiers().shift);
                return;
            }
            Tool::Label => {
                self.label_click(cx, event.position(), position, step);
                return;
            }
            Tool::Draw => {
                self.draw_click(cx, position, step, event.modifiers().shift);
                return;
            }
            Tool::Ruler => {
                self.ruler_click(cx, event.position(), event.modifiers().shift);
                return;
            }
            Tool::Net => {
                self.net_click(cx, position);
                return;
            }
            Tool::Select => {}
        }
        if event.click_count() == 2
            && let Some(index) = self.label_at(cx, event.position())
        {
            self.edit_label(cx, index);
            return;
        }
        if clicked.is_none() && self.grip_at(cx, event.position()).is_some() {
            return;
        }
        self.grip = None;

        if event.modifiers().shift {
            self.toggle_selected(clicked);
        } else {
            self.selected.clear();
            self.selected.extend(clicked);
        }
        cx.notify();
    }

    fn toggle_selected(&mut self, index: Option<usize>) {
        if let Some(i) = index
            && !self.selected.remove(&i)
        {
            self.selected.insert(i);
        }
    }

    fn move_click(
        &mut self,
        cx: &mut Context<Self>,
        clicked: Option<usize>,
        position: gds::Point,
        step: i64,
        shift: bool,
    ) {
        match self.move_anchor.take() {
            None => {
                if shift {
                    self.toggle_selected(clicked);
                } else {
                    let Some(i) = clicked else {
                        self.selected.clear();
                        cx.notify();
                        return;
                    };
                    if !self.selected.contains(&i) {
                        self.selected.clear();
                        self.selected.insert(i);
                    }
                    self.move_anchor = Some(position);
                }
            }
            Some(anchor) => {
                let offset = grid::snap(position - anchor, step);
                self.move_elements(cx, self.selected.iter().copied().collect(), offset);
            }
        }
        cx.notify();
    }

    fn draw_click(
        &mut self,
        cx: &mut Context<Self>,
        position: gds::Point,
        step: i64,
        square: bool,
    ) {
        let Some(layer) = self.active_layer else {
            return;
        };
        self.hidden_layers.remove(&layer);
        cx.notify();

        let Some(anchor) = self.draw_anchor else {
            self.draw_anchor = Some(grid::snap(position, step));
            return;
        };
        let corner = opposite_corner(anchor, position, step, square);
        let Some(rectangle) = gds::Boundary::rectangle(layer, anchor, corner) else {
            return;
        };
        self.draw_anchor = None;
        let replacement = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            let replacement = Edit::Draw(self.draw_mode).apply(cell, vec![rectangle])?;
            cx.notify();
            Some(replacement)
        });
        if let Some(replacement) = replacement {
            if !replacement.indices.is_empty() {
                self.selected.clear();
            }
            self.record(Action::Restore(replacement));
        }
    }

    pub fn viewport(&self) -> Option<Viewport> {
        self.viewport.get()
    }

    pub fn canvas_origin(&self) -> Point<Pixels> {
        self.canvas_bounds.get().origin
    }

    pub fn ruler_snap(&self, cx: &App, position: Point<Pixels>, straight: bool) -> Option<Snap> {
        let viewport = self.viewport.get()?;
        let edges: Vec<gds::Edge> = self
            .expanded
            .edges()
            .iter()
            .filter(|edge| self.is_layer_visible(edge.layer))
            .copied()
            .collect();
        Some(ruler::snap(
            viewport.screen_to_cell(position),
            self.ruler_anchor.filter(|_| straight),
            &edges,
            viewport.scale,
            grid::snap_step(self.db_unit(cx)),
        ))
    }

    pub fn ruler_to(&self, end: gds::Point) -> Option<Ruler> {
        Ruler::new(self.ruler_anchor?, end)
    }

    fn ruler_click(&mut self, cx: &mut Context<Self>, position: Point<Pixels>, straight: bool) {
        let Some(snap) = self.ruler_snap(cx, position, straight) else {
            return;
        };
        if self.ruler_anchor.is_none() {
            self.ruler_anchor = Some(snap.point);
        } else if let Some(ruler) = self.ruler_to(snap.point) {
            self.ruler_anchor = None;
            self.change_rulers(self.rulers.iter().copied().chain([ruler]).collect());
        }
        cx.notify();
    }

    pub fn cancel_placement(&mut self, cx: &mut Context<Self>) {
        if self.cancel_label(cx) {
            return;
        }
        if self.cancel_edge_drag().is_some() || self.cancel_area_drag() {
            cx.notify();
            return;
        }
        let moving = self.move_anchor.take().is_some() || self.carried.take().is_some();
        let drawing = self.draw_anchor.take().is_some();
        let measuring = self.ruler_anchor.take().is_some();
        if moving || drawing || measuring {
            cx.notify();
            return;
        }
        if !self.selected.is_empty() {
            self.selected.clear();
        } else if self.focused_violation().is_some() {
            self.focused_violation = None;
        } else if self.focused_transistor().is_some() {
            self.focused_channel = None;
        } else if self.net_seed.is_some() {
            self.net_seed = None;
            self.highlighted_net = None;
        } else if !self.rulers.is_empty() {
            self.change_rulers(vec![]);
        } else {
            return;
        }
        cx.notify();
    }

    pub fn can_undo(&self) -> bool {
        self.ruler_anchor.is_some()
            || self.carried.is_some()
            || self
                .history
                .last()
                .is_some_and(|entry| !self.blocks_undo(entry))
    }

    pub fn can_redo(&self) -> bool {
        !self.is_placing()
            && self
                .undone
                .last()
                .is_some_and(|entry| !self.blocks_undo(entry))
    }

    fn blocks_undo(&self, entry: &HistoryEntry) -> bool {
        self.is_locked() && matches!(entry, HistoryEntry::Edit { .. })
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.cancel_label(cx) {
            return;
        }
        if self.cancel_edge_drag().is_some()
            || self.cancel_area_drag()
            || self.carried.take().is_some()
            || self.ruler_anchor.take().is_some()
        {
            cx.notify();
            return;
        }
        if self.can_undo()
            && let Some(entry) = self.history.pop()
        {
            let reverse = self.apply(cx, entry);
            self.undone.extend(reverse);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.label_edit.is_none()
            && self.can_redo()
            && let Some(entry) = self.undone.pop()
        {
            let reverse = self.apply(cx, entry);
            self.history.extend(reverse);
        }
    }

    fn apply(&mut self, cx: &mut Context<Self>, entry: HistoryEntry) -> Option<HistoryEntry> {
        cx.notify();
        let (cell, action) = match entry {
            HistoryEntry::Rulers(rulers) => {
                let previous = std::mem::replace(&mut self.rulers, rulers);
                return Some(HistoryEntry::Rulers(previous));
            }
            HistoryEntry::Edit { cell, action } => (cell, action),
        };
        self.set_current_cell(&cell, cx);
        self.selected.clear();
        self.hovered = None;
        self.move_anchor = None;
        self.modified = true;
        let action = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&cell)?;
            cx.notify();
            Some(action.apply(cell))
        })?;
        Some(HistoryEntry::Edit { cell, action })
    }

    fn lifted(&self) -> HashSet<usize> {
        if self.move_anchor.is_some() {
            return self.selected.clone();
        }
        self.stretching()
            .map(|drag| drag.grip.index)
            .into_iter()
            .collect()
    }

    fn update_cursor(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        let position = self.viewport.get().map(|vp| vp.screen_to_cell(position));
        self.set_pointer(position, cx);
    }

    fn mouse_left(&mut self, cx: &mut Context<Self>) {
        self.set_pointer(None, cx);
        let had_grip = self.grip.take().is_some();
        if self.hovered.take().is_some() || had_grip {
            cx.notify();
        }
    }

    pub fn update_hover(&mut self, cx: &mut Context<Self>, position: Point<Pixels>) {
        if self.current_tool.places_points() || self.is_placing() {
            return;
        }
        let grip = self.grip_at(cx, position);
        let hovered = self.element_at(cx, position).filter(|_| grip.is_none());
        if hovered != self.hovered || grip != self.grip {
            self.hovered = hovered;
            self.grip = grip;
            cx.notify();
        }
    }
}

fn is_drag(from: Point<Pixels>, to: Point<Pixels>) -> bool {
    let moved = to - from;
    moved.x.as_f32().hypot(moved.y.as_f32()) >= DRAG_THRESHOLD
}

impl Render for CellView {
    fn render(
        &mut self,
        _window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::prelude::Context<Self>,
    ) -> impl IntoElement {
        let library = self.library.read(cx);
        let extents = self.extents.clone();
        let cell = self.expanded.cell.clone();
        let viewport = self.viewport.clone();
        let canvas_bounds = self.canvas_bounds.clone();
        let layout_image = self.layout_image.clone();
        let label_areas = self.label_areas.clone();
        let overlay = Overlay {
            selected: self.selected.clone(),
            hovered: self.hovered,
            hidden_layers: self.hidden_layers.clone(),
            highlighted_layers: self.highlighted_layers.clone(),
            lifted: self.lifted(),
            grip: self.grip.map(|grip| grip.side),
            user_unit: library.user_unit,
            show_labels: self.show_labels,
            only_labels: self.highlighted_net.as_ref().map(|net| net.labels.clone()),
        };
        let mut violations = if self.show_violations && self.violations_lit {
            self.drc.visible_violations(&self.hidden_rules)
        } else {
            vec![]
        };
        let focused = self
            .focused_violation()
            .and(self.focused_violation)
            .map(|(_, violation)| violation);
        violations.extend(focused.filter(|focused| !violations.contains(focused)));
        let focused_area = self.focused_area();
        let net = self.highlighted_net.as_ref().map(|net| net.shapes.clone());
        let db_unit = library.db_unit;
        let snap_step = grid::snap_step(db_unit);
        let rulers = self.rulers.clone();
        let grip = self.stretching().map(|drag| drag.grip).or(self.grip);

        div()
            .id("cell-view")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .when(self.tool().places_points(), |view| {
                view.cursor(CursorStyle::Crosshair)
            })
            .when_some(grip, |view, grip| view.cursor(grip.cursor()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                    this.press(cx, event.position)
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.finish_drag(cx, event.modifiers.shift)
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _window, cx| {
                    this.finish_drag(cx, event.modifiers.shift)
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, event: &MouseDownEvent, _window, _cx| {
                    this.start_pan(event.position)
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, _, _window, _cx| this.cancel_press()),
            )
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                this.finish_drag(cx, event.modifiers().shift);
                if std::mem::take(&mut this.skip_click) || std::mem::take(&mut this.panning) {
                    return;
                }
                this.handle_click(cx, event, window)
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _window, cx| {
                if event.dragging() && this.edge_drag.is_some() {
                    this.drag_edge(cx, event.position);
                } else if event.dragging()
                    && this.tool() == Tool::Select
                    && this.carried.is_none()
                    && !this.panning
                {
                    this.drag_area(cx, event.position);
                } else if event.dragging() || event.pressed_button == Some(MouseButton::Middle) {
                    this.move_around(cx, event);
                } else {
                    this.finish_drag(cx, event.modifiers.shift);
                    this.update_hover(cx, event.position);
                }
                this.update_cursor(cx, event.position);
            }))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(|this, inside: &bool, _window, cx| {
                if !inside {
                    this.mouse_left(cx);
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| this.zoom(cx, event)))
            .on_modifiers_changed(cx.listener(|this, _, _window, cx| {
                if this.is_placing() {
                    this.pointer.update(cx, |_, cx| cx.notify());
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                let modifiers = event.keystroke.modifiers;
                match event.keystroke.key.as_str() {
                    "z" if modifiers.control && modifiers.shift => this.redo(cx),
                    "z" if modifiers.control => this.undo(cx),
                    "y" if modifiers.control => this.redo(cx),
                    "c" if modifiers.control => this.copy_to_clipboard(cx),
                    "v" if modifiers.control => this.paste(cx),
                    "delete" => this.delete_polygon(cx),
                    "f" => this.fit_to_screen(cx),
                    "v" => this.toggle_violations(cx),
                    "escape" => this.cancel_placement(cx),
                    c => println!("key: {}", c),
                }
            }))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, cx| {
                        canvas_bounds.set(bounds);
                        let vp = match viewport.get() {
                            Some(vp) => vp,
                            None => {
                                let Some(vp) = Viewport::fit(bounds, &extents, 0.9) else {
                                    return;
                                };
                                viewport.set(Some(vp));
                                vp
                            }
                        };

                        layout_image
                            .borrow_mut()
                            .paint(window, bounds, &vp, &cell, &overlay, snap_step);
                        if let Some(net) = &net {
                            painter::paint_net(window, bounds, &vp, net);
                        }
                        painter::paint_marks(window, &vp, &cell.elements, &overlay);
                        painter::paint_violations(window, &vp, &violations);
                        if let Some(area) = &focused_area {
                            painter::paint_focus(window, &vp, area);
                        }
                        *label_areas.borrow_mut() =
                            labels::paint(window, cx, bounds, &vp, &cell.elements, &overlay);
                        ruler::paint(window, cx, bounds, &vp, &rulers, db_unit);
                    },
                )
                .size_full(),
            )
            .child(zoom_controls(self.labels_visible(), cx))
    }
}
