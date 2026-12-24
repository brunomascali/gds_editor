use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashSet},
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gds::{EdgeRelation, Library, Rect, Replacement, Turn};
use gpui_kit::{
    App, AppContext, Bounds, ClickEvent, Context, CursorStyle, Entity, FocusHandle,
    HoverListenerMode, InteractiveElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollEvent,
    StatefulInteractiveElement, Styled, Task, Window, canvas, div,
    prelude::{FluentBuilder, IntoElement},
    px,
};

use crate::{
    action::{Action, HistoryEntry},
    drc::DrcStatus,
    expanded::Expanded,
    grid, labels, layers,
    painter::{self, Overlay},
    placement::{Edit, Placement, Pointer, Preview, opposite_corner},
    raster::LayoutImage,
    ruler::{self, Ruler, Snap},
    stretch::{EdgeDrag, Grip},
    toolbar::{DrawMode, Tool},
    units::MICRONS_PER_METER,
    viewport::Viewport,
    zoom_controls::zoom_controls,
};

pub const RULES_PATH: &str = "../gds/rules/freepdk45.toml";
const BLINK_INTERVAL: Duration = Duration::from_millis(500);
const DRAG_THRESHOLD: f32 = 6.0;
const ZOOM_BUTTON_FACTOR: f32 = 1.25;
const VIOLATION_CONTEXT_MICRONS: f64 = 1.;

pub struct CellView {
    library: Entity<Library>,
    current_cell: String,
    expanded: Expanded,

    viewport: Rc<Cell<Option<Viewport>>>,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    layout_image: Rc<RefCell<LayoutImage>>,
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
    copy_anchor: Option<gds::Point>,
    draw_anchor: Option<gds::Point>,
    ruler_anchor: Option<gds::Point>,
    rulers: Vec<Ruler>,
    focus_handle: FocusHandle,
    history: Vec<HistoryEntry>,
    extents: Rect,
    drc: DrcStatus,
    live_drc: bool,
    refresh: Option<Task<()>>,
    hidden_rules: HashSet<String>,
    show_violations: bool,
    violations_lit: bool,
    focused_violation: Option<(usize, EdgeRelation)>,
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
        Self {
            library,
            current_cell,
            expanded,
            viewport: Rc::new(Cell::new(None)),
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            layout_image: Rc::default(),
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
            copy_anchor: None,
            draw_anchor: None,
            ruler_anchor: None,
            rulers: vec![],
            focus_handle: cx.focus_handle(),
            history: vec![],
            extents,
            drc: DrcStatus::NotRun,
            live_drc: true,
            refresh: None,
            hidden_rules: HashSet::new(),
            show_violations: true,
            violations_lit: true,
            focused_violation: None,
            blink: None,
            start_mouse: None,
            press_position: None,
            panning: false,
            skip_click: false,
            current_tool: Tool::Select,
            draw_mode: DrawMode::Draw,
            path,
            modified: false,
        }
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
        self.current_cell = name.to_string();
        self.expanded = Expanded::new(self.library.read(cx), name);
        self.extents = self.library.read(cx).cell_extents(name);
        self.viewport.set(None);
        self.selected.clear();
        self.highlighted_layers.clear();
        self.drc = DrcStatus::NotRun;
        self.focused_violation = None;
        self.refresh = None;
        self.hovered = None;
        self.grip = None;
        self.edge_drag = None;
        self.area_drag = None;
        self.set_pointer(None, cx);
        self.move_anchor = None;
        self.copy_anchor = None;
        self.draw_anchor = None;
        self.ruler_anchor = None;
        self.rulers.clear();
        self.history
            .retain(|entry| matches!(entry, HistoryEntry::Edit { .. }));
        self.cancel_press();
        cx.notify();
    }

    pub fn open(&mut self, library: Library, path: PathBuf, cx: &mut Context<Self>) {
        let Some(name) = library.top_cell().map(|cell| cell.name.clone()) else {
            return;
        };
        self.library.update(cx, |current, cx| {
            *current = library;
            cx.notify();
        });
        self.show_cell(&name, cx);
        self.history.clear();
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
            self.copy_anchor = None;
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
        cx.notify();
    }

    fn deselect_layer(&mut self, layer: i16, cx: &App) {
        let mut selected = std::mem::take(&mut self.selected);
        let elements = &self.get_cell(cx).elements;
        selected.retain(|&i| {
            !matches!(&elements[i], gds::Element::Boundary(boundary) if boundary.layer == layer)
        });
        self.selected = selected;
        self.hovered = None;
        self.grip = None;
        if self.selected.is_empty() {
            self.move_anchor = None;
            self.copy_anchor = None;
        }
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
            || self.copy_anchor.is_some()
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
            let gds::Element::Boundary(boundary) = self.get_cell(cx).elements.get(index)? else {
                return None;
            };
            return Some(Placement::Stretch {
                boundary: boundary.clone(),
                side,
                position: drag.position(grid::snap_step(self.db_unit(cx)))?,
            });
        }
        if let Some(anchor) = self.move_anchor.or(self.copy_anchor) {
            return Some(Placement::Move {
                boundaries: self.selected_boundaries(cx),
                anchor,
            });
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

    pub fn selected_boundary<'a>(&self, cx: &'a App) -> Option<&'a gds::Boundary> {
        if self.selected.len() != 1 {
            return None;
        }
        let index = *self.selected.iter().next()?;
        match self.get_cell(cx).elements.get(index)? {
            gds::Element::Boundary(boundary) => Some(boundary),
            _ => None,
        }
    }

    fn selected_boundaries(&self, cx: &App) -> Vec<gds::Boundary> {
        let elements = &self.get_cell(cx).elements;
        let mut indices: Vec<usize> = self.selected.iter().copied().collect();
        indices.sort_unstable();
        indices
            .into_iter()
            .filter_map(|i| match elements.get(i)? {
                gds::Element::Boundary(boundary) => Some(boundary.clone()),
                _ => None,
            })
            .collect()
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
        self.current_tool = tool;
        self.hovered = None;
        self.grip = None;
        self.edge_drag = None;
        self.area_drag = None;
        self.move_anchor = None;
        self.copy_anchor = None;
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
        if self.is_locked() {
            return;
        }
        self.copy_anchor = None;
        let mut indices: Vec<usize> = self.selected.drain().collect();
        indices.sort_unstable_by(|a, b| b.cmp(a));

        let action = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&self.current_cell)?;
            let action = match indices.as_slice() {
                [] => return None,
                &[index] => Action::DeleteElement {
                    index,
                    element: cell.remove_element(index),
                },
                _ => Action::DeleteElements {
                    elements: cell.remove_elements(indices.iter().copied()),
                    indices,
                },
            };
            cx.notify();
            Some(action)
        });
        if let Some(action) = action {
            self.record(action);
        }
    }

    pub fn copy_selection(&mut self, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        let points = self
            .selected_boundaries(cx)
            .into_iter()
            .flat_map(|boundary| boundary.coordinates);
        self.copy_anchor = Rect::around(points).map(|Rect { min, max }| {
            let middle = |a: i32, b: i32| ((i64::from(a) + i64::from(b)) / 2) as i32;
            gds::Point::new(middle(min.x, max.x), middle(min.y, max.y))
        });
        self.move_anchor = None;
        self.draw_anchor = None;
        self.hovered = None;
        self.grip = None;
        cx.notify();
    }

    fn place_copy(
        &mut self,
        cx: &mut Context<Self>,
        anchor: gds::Point,
        position: gds::Point,
        step: i64,
    ) {
        self.copy_anchor = None;
        cx.notify();
        let boundaries = self.selected_boundaries(cx);
        let copies = Placement::Move {
            boundaries: boundaries.clone(),
            anchor,
        }
        .shapes(position, step, false);
        if copies == boundaries {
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
        self.selected_boundaries(cx)
            .iter()
            .map(|boundary| boundary.layer)
            .collect()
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
        self.record(Action::Replace(replacement));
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
        if self.current_tool != Tool::Select || self.is_locked() || self.copy_anchor.is_some() {
            return None;
        }
        let viewport = self.viewport.get()?;
        let elements = &self.get_cell(cx).elements;
        let selected = self
            .selected
            .iter()
            .filter_map(|&index| match elements.get(index)? {
                gds::Element::Boundary(boundary) => Some((index, boundary)),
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
            .flat_map(|area| self.get_cell(cx).boundaries_inside(area))
            .filter(|(_, boundary)| self.is_layer_visible(boundary.layer))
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
        self.cancel_edge_drag();
        self.edge_drag = None;
        self.move_anchor = None;
        self.copy_anchor = None;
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
        let context = VIOLATION_CONTEXT_MICRONS / (self.db_unit(cx) * MICRONS_PER_METER);
        if let Some(mut vp) = self.viewport.get()
            && let Some(area) = Rect::around(violation.region())
        {
            vp.look_at(self.canvas_bounds.get(), &area, context as f32);
            self.viewport.set(Some(vp));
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

    pub fn save_to(&mut self, path: PathBuf, cx: &mut Context<Self>) -> io::Result<()> {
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
        let Some(viewport) = self.viewport.get() else {
            return;
        };
        let position = viewport.screen_to_cell(event.position());
        let step = grid::snap_step(self.db_unit(cx));
        if let Some(anchor) = self.copy_anchor {
            self.place_copy(cx, anchor, position, step);
            return;
        }
        match self.current_tool {
            Tool::Move | Tool::Draw if self.is_locked() => return,
            Tool::Move => {
                self.move_click(cx, position, step, event.modifiers().shift);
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
            Tool::Select => {}
        }
        let clicked = self.visible_boundary_at(cx, position);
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

    fn move_click(&mut self, cx: &mut Context<Self>, position: gds::Point, step: i64, shift: bool) {
        match self.move_anchor.take() {
            None => {
                let clicked = self.visible_boundary_at(cx, position);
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
                let indices: Vec<usize> = self.selected.iter().copied().collect();
                if offset != gds::Point::default() && !indices.is_empty() {
                    self.library.update(cx, |library, cx| {
                        if let Some(cell) = library.cell_mut(&self.current_cell) {
                            cell.translate_elements(indices.iter().copied(), offset);
                            cx.notify();
                        }
                    });
                    self.record(Action::MoveElements { indices, offset });
                }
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
            self.record(Action::Replace(replacement));
        }
    }

    pub fn viewport(&self) -> Option<Viewport> {
        self.viewport.get()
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
            self.rulers.push(ruler);
            self.ruler_anchor = None;
            self.history.push(HistoryEntry::RulerAdded);
        }
        cx.notify();
    }

    pub fn cancel_placement(&mut self, cx: &mut Context<Self>) {
        if self.cancel_edge_drag().is_some() || self.cancel_area_drag() {
            cx.notify();
            return;
        }
        let moving = self.move_anchor.take().is_some() || self.copy_anchor.take().is_some();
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
        } else if !self.rulers.is_empty() {
            let rulers = std::mem::take(&mut self.rulers);
            self.history.push(HistoryEntry::RulersCleared(rulers));
        } else {
            return;
        }
        cx.notify();
    }

    pub fn can_undo(&self) -> bool {
        self.ruler_anchor.is_some()
            || self.copy_anchor.is_some()
            || self
                .history
                .last()
                .is_some_and(|entry| !self.blocks_undo(entry))
    }

    fn blocks_undo(&self, entry: &HistoryEntry) -> bool {
        self.is_locked() && matches!(entry, HistoryEntry::Edit { .. })
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.cancel_edge_drag().is_some()
            || self.cancel_area_drag()
            || self.copy_anchor.take().is_some()
            || self.ruler_anchor.take().is_some()
        {
            cx.notify();
            return;
        }
        if self
            .history
            .last()
            .is_some_and(|entry| self.blocks_undo(entry))
        {
            return;
        }
        match self.history.pop() {
            Some(HistoryEntry::Edit { cell, action }) => self.undo_edit(cx, cell, action),
            Some(HistoryEntry::RulerAdded) => {
                self.rulers.pop();
                cx.notify();
            }
            Some(HistoryEntry::RulersCleared(rulers)) => {
                self.rulers = rulers;
                cx.notify();
            }
            None => {}
        }
    }

    fn undo_edit(&mut self, cx: &mut Context<Self>, cell: String, action: Action) {
        self.set_current_cell(&cell, cx);
        self.selected.clear();
        self.modified = true;

        self.library.update(cx, |library, cx| {
            let Some(cell) = library.cell_mut(&cell) else {
                return;
            };
            match action {
                Action::Replace(replacement) => cell.restore(replacement),
                Action::DeleteElement { index, element } => {
                    cell.add_element(index, element);
                }
                Action::DeleteElements { indices, elements } => {
                    cell.add_elements(indices, elements);
                }
                Action::MoveElements { indices, offset } => {
                    cell.translate_elements(indices, gds::Point::default() - offset);
                }
            };
            cx.notify();
        });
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
        let hovered = self.viewport.get().and_then(|viewport| {
            let point = viewport.screen_to_cell(position);
            self.visible_boundary_at(cx, point)
        });
        let hovered = hovered.filter(|_| grip.is_none());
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
        let overlay = Overlay {
            selected: self.selected.clone(),
            hovered: self.hovered,
            hidden_layers: self.hidden_layers.clone(),
            highlighted_layers: self.highlighted_layers.clone(),
            lifted: self.lifted(),
            grip: self.grip.map(|grip| grip.side),
            user_unit: library.user_unit,
            show_labels: self.show_labels,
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
                    && this.copy_anchor.is_none()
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
                match event.keystroke.key.as_str() {
                    "delete" => this.delete_polygon(cx),
                    "f" => this.fit_to_screen(cx),
                    "v" => this.toggle_violations(cx),
                    "escape" => this.cancel_placement(cx),
                    "z" if event.keystroke.modifiers.control => this.undo(cx),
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
                        painter::paint_marks(window, &vp, &cell.elements, &overlay);
                        painter::paint_violations(window, &vp, &violations);
                        if let Some(violation) = &focused {
                            painter::paint_focus(window, &vp, violation);
                        }
                        labels::paint(window, cx, bounds, &vp, &cell.elements, &overlay);
                        ruler::paint(window, cx, bounds, &vp, &rulers, db_unit);
                    },
                )
                .size_full(),
            )
            .child(zoom_controls(self.labels_visible(), cx))
    }
}
