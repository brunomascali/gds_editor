use std::{cell::Cell, collections::HashSet, rc::Rc, sync::Arc};

use gds::{Boundary, Edge, EdgeRelation, Element, Point, Rect, Replacement, RuleFile, Text};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, Pixels, Render, Styled, Task, Window,
    canvas, point, px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    drc::{
        RULES_PATH,
        live::{Change, LiveViolation, worst_of_each_rule},
    },
    editing::{
        ruler,
        tool::{DrawMode, Tool},
    },
    rendering::{
        grid,
        labels::{self, Label},
        painter,
        viewport::Viewport,
    },
    theme::colors,
};

const MAX_VIOLATION_LINES: usize = 4;
const VIOLATION_LINE_HEIGHT_PX: f32 = 16.0;
const VIOLATION_GAP_PX: f32 = 18.0;

#[derive(Debug, Default)]
pub struct Pointer {
    pub position: Option<Point>,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Draw(DrawMode),
    Replace(Vec<usize>),
}

impl Edit {
    pub fn apply(self, cell: &mut gds::Cell, mut shapes: Vec<Boundary>) -> Option<Replacement> {
        let mode = match self {
            Self::Replace(indices) => return Some(cell.replace(indices, shapes)),
            Self::Draw(mode) => mode,
        };
        let shape = shapes.pop()?;
        match mode {
            DrawMode::Draw => Some(cell.add_boundary(shape)),
            DrawMode::Merge => cell.merge_boundary(shape),
            DrawMode::Erase => cell.erase_boundary(&shape),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Carried {
    pub elements: Vec<Element>,
    pub anchor: Point,
}

impl Carried {
    pub fn by_the_middle(elements: Vec<Element>) -> Option<Self> {
        let points = elements.iter().flat_map(|element| element.points());
        let Rect { min, max } = Rect::around(points.copied())?;
        let middle = |a: i32, b: i32| ((i64::from(a) + i64::from(b)) / 2) as i32;
        let anchor = Point::new(middle(min.x, max.x), middle(min.y, max.y));
        Some(Self { elements, anchor })
    }

    pub fn moved(mut self, mouse: Point, snap_step: i64) -> Vec<Element> {
        let offset = grid::snap(mouse - self.anchor, snap_step);
        for element in &mut self.elements {
            element.translate(offset);
        }
        self.elements
    }
}

#[derive(Clone)]
pub enum Placement {
    Draw {
        mode: DrawMode,
        layer: i16,
        anchor: Point,
    },
    Move(Carried),
    Stretch {
        boundary: Boundary,
        side: Edge,
        position: i32,
    },
}

pub fn opposite_corner(anchor: Point, mouse: Point, snap_step: i64, square: bool) -> Point {
    let corner = grid::snap(mouse, snap_step);
    if !square {
        return corner;
    }
    let offset = corner - anchor;
    let side = offset.x.abs().max(offset.y.abs());
    let along = |distance: i32| if distance < 0 { -side } else { side };
    anchor + Point::new(along(offset.x), along(offset.y))
}

impl Placement {
    pub fn shapes(self, mouse: Point, snap_step: i64, square: bool) -> Vec<Boundary> {
        match self {
            Self::Draw { layer, anchor, .. } => Boundary::rectangle(
                layer,
                anchor,
                opposite_corner(anchor, mouse, snap_step, square),
            )
            .into_iter()
            .collect(),
            Self::Move(carried) => carried
                .moved(mouse, snap_step)
                .into_iter()
                .filter_map(|element| match element {
                    Element::Boundary(boundary) => Some(boundary),
                    _ => None,
                })
                .collect(),
            Self::Stretch {
                boundary,
                side,
                position,
            } => boundary
                .stretch(&side, position, snap_step as i32)
                .unwrap_or_else(|| vec![boundary]),
        }
    }
}

pub struct Preview {
    pub placement: Placement,
    pub viewport: Rc<Cell<Option<Viewport>>>,
    pub highlighted_layers: HashSet<i16>,
    pub snap_step: i64,
}

impl Preview {
    fn shapes(&self, window: &Window) -> Option<Vec<Boundary>> {
        let mouse = self.viewport.get()?.screen_to_cell(window.mouse_position());
        let square = window.modifiers().shift;
        Some(self.placement.clone().shapes(mouse, self.snap_step, square))
    }

    fn labels(&self, vp: &Viewport, window: &Window) -> Vec<Text> {
        let Placement::Move(carried) = &self.placement else {
            return vec![];
        };
        let labels = Carried {
            elements: carried
                .elements
                .iter()
                .filter(|element| matches!(element, Element::Text(_)))
                .cloned()
                .collect(),
            anchor: carried.anchor,
        };
        labels
            .moved(vp.screen_to_cell(window.mouse_position()), self.snap_step)
            .into_iter()
            .filter_map(|element| match element {
                Element::Text(text) => Some(text),
                _ => None,
            })
            .collect()
    }

    fn paint(self, window: &mut Window, cx: &mut App, bounds: Bounds<Pixels>, failed: bool) {
        let Some((vp, shapes)) = self.viewport.get().zip(self.shapes(window)) else {
            return;
        };
        let selected = matches!(
            self.placement,
            Placement::Move(_) | Placement::Stretch { .. }
        );
        let erasing = matches!(
            self.placement,
            Placement::Draw {
                mode: DrawMode::Erase,
                ..
            }
        );
        if erasing {
            painter::paint_eraser(window, &vp, &shapes);
            return;
        }
        let outline = match (failed, selected) {
            (true, _) => Some(colors::DRC_FAILED),
            (false, true) => Some(colors::SELECTION),
            (false, false) => None,
        };
        painter::paint_placement(window, &vp, &shapes, &self.highlighted_layers, outline);
        let labels = self.labels(&vp, window);
        labels::paint_moving(window, cx, bounds, &vp, &labels);
    }
}

#[derive(Default)]
struct LiveCheck {
    rules: Option<Arc<RuleFile>>,
    running: Option<Task<()>>,
    checked: Vec<Boundary>,
    violations: Vec<LiveViolation>,
}

pub struct PlacementPreview {
    cell_view: Entity<CellView>,
    live_check: LiveCheck,
}

impl PlacementPreview {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        let pointer = cell_view.read(cx).pointer().clone();
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        cx.observe(&pointer, |this, _, cx| {
            if this.cell_view.read(cx).follows_pointer() {
                cx.notify();
            }
        })
        .detach();
        Self {
            cell_view,
            live_check: LiveCheck::default(),
        }
    }

    fn update_live_check(
        &mut self,
        preview: Option<&Preview>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let cell_view = self.cell_view.read(cx);
        let shapes = preview
            .filter(|_| cell_view.is_live_drc())
            .and_then(|preview| preview.shapes(window));
        let Some(shapes) = shapes else {
            self.live_check = LiveCheck::default();
            return;
        };
        let check = &mut self.live_check;
        if check.running.is_some() || check.checked == shapes {
            return;
        }
        if shapes.is_empty() {
            check.checked.clear();
            check.violations.clear();
            return;
        }

        let rules = check.rules.get_or_insert_with(|| {
            let rules = RuleFile::read(RULES_PATH).unwrap_or_else(|error| {
                println!("Live DRC could not read {RULES_PATH}: {error}");
                RuleFile::default()
            });
            Arc::new(rules)
        });
        let rules = rules.clone();
        let cell = cell_view.expanded_cell().clone();
        let edit = cell_view.pending_edit();
        let db_unit = cell_view.db_unit(cx);
        let check = cx.background_spawn({
            let shapes = shapes.clone();
            async move {
                Change::new(cell.as_ref().clone(), |cell| edit.apply(cell, shapes))
                    .map(|change| change.new_violations(&rules, db_unit))
                    .unwrap_or_default()
            }
        });
        self.live_check.running = Some(cx.spawn(async move |this, cx| {
            let violations = check.await;
            let _ = this.update(cx, |this, cx| {
                this.live_check.running = None;
                this.live_check.checked = shapes;
                this.live_check.violations = violations;
                cx.notify();
            });
        }));
    }
}

fn paint_violations(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    violations: &[LiveViolation],
    db_unit: f64,
) {
    let relations: Vec<EdgeRelation> = violations.iter().map(|v| v.relation).collect();
    painter::paint_violations(window, vp, &relations);

    let worst = worst_of_each_rule(violations);
    let mut lines: Vec<String> = worst
        .iter()
        .take(MAX_VIOLATION_LINES)
        .map(|violation| violation.text(db_unit))
        .collect();
    if worst.len() > lines.len() {
        lines.push(format!("+{} more", worst.len() - lines.len()));
    }

    let mouse = window.mouse_position();
    let (gap, anchor) = if mouse.x > bounds.center().x {
        (-VIOLATION_GAP_PX, (1., 0.))
    } else {
        (VIOLATION_GAP_PX, (0., 0.))
    };
    for (i, text) in lines.into_iter().enumerate() {
        let down = VIOLATION_GAP_PX + i as f32 * VIOLATION_LINE_HEIGHT_PX;
        let label = Label {
            position: mouse + point(px(gap), px(down)),
            anchor,
            text,
            color: rgb(colors::DRC_FAILED).into(),
            has_backing: true,
        };
        labels::paint_label(window, cx, bounds, label);
    }
}

impl Render for PlacementPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = self.cell_view.read(cx).preview(cx);
        self.update_live_check(preview.as_ref(), window, cx);
        let cell_view = self.cell_view.read(cx);
        let violations: Vec<LiveViolation> = self
            .live_check
            .violations
            .iter()
            .filter(|violation| {
                cell_view.violations_visible() && cell_view.is_rule_visible(&violation.rule)
            })
            .cloned()
            .collect();
        let cell_view = self.cell_view.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                if let Some(preview) = preview {
                    preview.paint(window, cx, bounds, !violations.is_empty());
                }
                let (mouse, straight) = (window.mouse_position(), window.modifiers().shift);
                let cell_view = cell_view.read(cx);
                if let Some((vp, area)) = cell_view.viewport().zip(cell_view.selection_area()) {
                    painter::paint_area(window, &vp, &area);
                }
                if let Some(vp) = cell_view.viewport()
                    && !violations.is_empty()
                {
                    let db_unit = cell_view.db_unit(cx);
                    paint_violations(window, cx, bounds, &vp, &violations, db_unit);
                    return;
                }
                if cell_view.tool() != Tool::Ruler
                    || cell_view.pointer().read(cx).position.is_none()
                {
                    return;
                }
                let db_unit = cell_view.db_unit(cx);
                if let Some(vp) = cell_view.viewport()
                    && let Some(snap) = cell_view.ruler_snap(cx, mouse, straight)
                {
                    let ruler = cell_view.ruler_to(snap.point);
                    ruler::paint(window, cx, bounds, &vp, ruler.as_slice(), db_unit);
                    ruler::paint_snap(window, &vp, snap);
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_snaps_the_corner_under_the_mouse() {
        let shapes = |mouse| {
            Placement::Draw {
                mode: DrawMode::Draw,
                layer: 11,
                anchor: Point::new(0, 0),
            }
            .shapes(mouse, 25, false)
        };
        let expected = Boundary::rectangle(11, Point::new(0, 0), Point::new(100, 50));
        assert_eq!(shapes(Point::new(104, 41)), Vec::from_iter(expected));
        assert!(shapes(Point::new(104, 3)).is_empty());
    }

    #[test]
    fn squares_take_the_longer_side_towards_the_mouse() {
        let anchor = Point::new(100, 100);
        let corner = |x, y| opposite_corner(anchor, Point::new(x, y), 25, true);
        assert_eq!(corner(204, 141), Point::new(200, 200));
        assert_eq!(corner(80, 251), Point::new(-50, 250));
        assert_eq!(corner(0, 99), Point::new(0, 200));
        assert_eq!(corner(60, 0), Point::new(0, 0));
        assert_eq!(corner(101, 99), anchor);
    }

    #[test]
    fn moving_offsets_every_boundary_by_whole_steps() {
        let rectangle = |x, y| {
            let corner = Point::new(x, y);
            Boundary::rectangle(11, corner, corner + Point::new(10, 10)).unwrap()
        };
        let placement = Placement::Move(Carried {
            elements: vec![rectangle(3, 4).into(), rectangle(50, 60).into()],
            anchor: Point::new(5, 5),
        });
        assert_eq!(
            placement.shapes(Point::new(31, 4), 25, false),
            [rectangle(28, 4), rectangle(75, 60)]
        );
    }
    #[test]
    fn copies_are_carried_by_their_middle() {
        let label = Text {
            position: Point::new(30, 40),
            ..Default::default()
        };
        let square = Boundary::rectangle(11, Point::new(0, 0), Point::new(10, 10)).unwrap();
        let carried = Carried::by_the_middle(vec![square.into(), label.into()]).unwrap();
        assert_eq!(carried.anchor, Point::new(15, 20));
        let moved = carried.moved(Point::new(66, 20), 25);
        assert_eq!(moved[0].points()[0], Point::new(50, 0));
        assert_eq!(moved[1].points(), [Point::new(80, 40)]);
        assert!(Carried::by_the_middle(vec![]).is_none());
    }
}
