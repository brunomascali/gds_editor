use std::collections::{BTreeMap, HashSet};

use gds::{EdgeRelation, Element};
use gpui_kit::{PathBuilder, Pixels, Point, Window, px, rgb};

use crate::{colors, grid, layers, viewport::Viewport};

const SELECTION_WIDTH_PX: f32 = 2.0;
const HOVER_WIDTH_PX: f32 = 1.5;
const LAYER_OUTLINE_WIDTH_PX: f32 = 1.5;
const VIOLATION_EDGE_WIDTH_PX: f32 = 2.0;
const VIOLATION_SIDE_WIDTH_PX: f32 = 1.0;
const VIOLATION_SIDE_DASH_PX: [f32; 2] = [4.0, 3.0];

#[derive(Debug, Clone, Default)]
pub struct Overlay {
    pub selected: HashSet<usize>,
    pub hovered: Option<usize>,
    pub hidden_layers: HashSet<i16>,
    pub highlighted_layers: HashSet<i16>,
    pub move_anchor: Option<gds::Point>,
    pub user_unit: f64,
    pub snap_step: i64,
}

pub fn paint_cell(window: &mut Window, vp: &Viewport, elements: &[Element], overlay: &Overlay) {
    let move_offset = overlay
        .move_anchor
        .map(|anchor| {
            grid::snap(
                vp.screen_to_cell(window.mouse_position()) - anchor,
                overlay.snap_step,
            )
        })
        .unwrap_or_default();
    let hovered = overlay.hovered.filter(|i| !overlay.selected.contains(i));

    let mut fills: BTreeMap<i16, PathBuilder> = BTreeMap::new();
    let mut outlines: BTreeMap<i16, PathBuilder> = BTreeMap::new();
    let mut selection = PathBuilder::stroke(px(SELECTION_WIDTH_PX));
    let mut hover = PathBuilder::stroke(px(HOVER_WIDTH_PX));

    for (i, element) in elements.iter().enumerate() {
        let Element::Boundary(boundary) = element else {
            continue;
        };
        if overlay.hidden_layers.contains(&boundary.layer) {
            continue;
        }
        let to_screen = |offset: gds::Point| {
            boundary
                .coordinates
                .iter()
                .map(move |&p| vp.cell_to_screen(p + offset))
        };

        let filled = layers::is_filled(boundary.layer);
        if filled {
            let fill = fills
                .entry(boundary.layer)
                .or_insert_with(PathBuilder::fill);
            trace(fill, to_screen(gds::Point::default()));
            if overlay.move_anchor.is_some() && overlay.selected.contains(&i) {
                trace(fill, to_screen(move_offset));
            }
        }
        if !filled || overlay.highlighted_layers.contains(&boundary.layer) {
            let outline = outlines
                .entry(boundary.layer)
                .or_insert_with(|| PathBuilder::stroke(px(LAYER_OUTLINE_WIDTH_PX)));
            trace(outline, to_screen(gds::Point::default()));
        }

        if overlay.selected.contains(&i) {
            trace(&mut selection, to_screen(move_offset));
        } else if hovered == Some(i) {
            trace(&mut hover, to_screen(gds::Point::default()));
        }
    }

    for (layer, path) in fills {
        if let Ok(path) = path.build() {
            let color = if overlay.highlighted_layers.contains(&layer) {
                colors::layer_highlight_color(layer)
            } else {
                colors::layer_color(layer)
            };
            window.paint_path(path, color);
        }
    }

    for (layer, path) in outlines {
        if let Ok(path) = path.build() {
            let color = if overlay.highlighted_layers.contains(&layer) {
                colors::layer_outline_color(layer)
            } else {
                colors::layer_color(layer)
            };
            window.paint_path(path, color);
        }
    }

    if hovered.is_some()
        && let Ok(path) = hover.build()
    {
        window.paint_path(path, colors::hover_color());
    }

    if !overlay.selected.is_empty()
        && let Ok(path) = selection.build()
    {
        window.paint_path(path, rgb(colors::SELECTION));
    }
}

pub fn paint_violations(window: &mut Window, vp: &Viewport, violations: &[EdgeRelation]) {
    let mut edges = PathBuilder::stroke(px(VIOLATION_EDGE_WIDTH_PX));
    let mut sides = PathBuilder::stroke(px(VIOLATION_SIDE_WIDTH_PX))
        .dash_array(&VIOLATION_SIDE_DASH_PX.map(px));

    for violation in violations {
        let corners = violation.region().map(|p| vp.cell_to_screen(p));
        let mut fill = PathBuilder::fill();
        trace(&mut fill, corners);
        if let Ok(path) = fill.build() {
            window.paint_path(path, colors::violation_color());
        }

        let [first_start, first_end, second_start, second_end] = corners;
        segment(&mut edges, first_start, first_end);
        segment(&mut edges, second_start, second_end);
        segment(&mut sides, first_end, second_start);
        segment(&mut sides, second_end, first_start);
    }

    if violations.is_empty() {
        return;
    }
    for path in [sides, edges] {
        if let Ok(path) = path.build() {
            window.paint_path(path, colors::violation_outline_color());
        }
    }
}

fn segment(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>) {
    path.move_to(from);
    path.line_to(to);
}

fn trace(path: &mut PathBuilder, points: impl IntoIterator<Item = Point<Pixels>>) {
    let mut points = points.into_iter();
    let Some(first) = points.next() else {
        return;
    };
    path.move_to(first);
    for p in points {
        path.line_to(p);
    }
    path.close();
}
