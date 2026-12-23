use std::collections::{BTreeMap, HashSet};

use gds::{EdgeRelation, Element};
use gpui_kit::{Bounds, PathBuilder, Pixels, Point, Rgba, Window, px, rgb};

use crate::{
    colors, grid,
    layers::{self, LayerStyle},
    viewport::Viewport,
};

const SELECTION_WIDTH_PX: f32 = 2.0;
const HOVER_WIDTH_PX: f32 = 1.5;
const LAYER_OUTLINE_WIDTH_PX: f32 = 1.0;
const LAYER_HIGHLIGHT_WIDTH_PX: f32 = 2.0;
const LAYER_DASH_PX: [f32; 2] = [6.0, 4.0];
const MIN_CROSSED_SIZE_PX: f32 = 8.0;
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
    pub show_labels: bool,
}

struct LayerPaths {
    fill: PathBuilder,
    outline: PathBuilder,
}

impl LayerPaths {
    fn new(style: LayerStyle, highlighted: bool) -> Self {
        let width = if highlighted {
            LAYER_HIGHLIGHT_WIDTH_PX
        } else {
            LAYER_OUTLINE_WIDTH_PX
        };
        let outline = PathBuilder::stroke(px(width));
        Self {
            fill: PathBuilder::fill(),
            outline: match style {
                LayerStyle::Dashed => outline.dash_array(&LAYER_DASH_PX.map(px)),
                _ => outline,
            },
        }
    }

    fn add(&mut self, style: LayerStyle, points: &[Point<Pixels>]) {
        if matches!(style, LayerStyle::Filled | LayerStyle::Cut) {
            trace(&mut self.fill, points.iter().copied());
        }
        trace(&mut self.outline, points.iter().copied());
        if style == LayerStyle::Cut {
            for (from, to) in cross(points).into_iter().flatten() {
                segment(&mut self.outline, from, to);
            }
        }
    }
}

type Segment = (Point<Pixels>, Point<Pixels>);

fn cross(points: &[Point<Pixels>]) -> Option<[Segment; 2]> {
    let corners = match points {
        [corners @ .., last] if corners.first() == Some(last) => corners,
        corners => corners,
    };
    let &[a, b, c, d] = corners else {
        return None;
    };
    let diagonal = c - a;
    let size = diagonal.x.as_f32().abs().min(diagonal.y.as_f32().abs());
    (size >= MIN_CROSSED_SIZE_PX).then_some([(a, c), (b, d)])
}

pub fn paint_cross(window: &mut Window, bounds: Bounds<Pixels>, color: Rgba) {
    let mut path = PathBuilder::stroke(px(LAYER_OUTLINE_WIDTH_PX));
    segment(&mut path, bounds.origin, bounds.bottom_right());
    segment(&mut path, bounds.top_right(), bounds.bottom_left());
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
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

    let mut paths: BTreeMap<(LayerStyle, i16), LayerPaths> = BTreeMap::new();
    let mut selection = PathBuilder::stroke(px(SELECTION_WIDTH_PX));
    let mut hover = PathBuilder::stroke(px(HOVER_WIDTH_PX));

    for (i, element) in elements.iter().enumerate() {
        let Element::Boundary(boundary) = element else {
            continue;
        };
        let layer = boundary.layer;
        if overlay.hidden_layers.contains(&layer) {
            continue;
        }
        let to_screen = |offset: gds::Point| -> Vec<Point<Pixels>> {
            boundary
                .coordinates
                .iter()
                .map(|&p| vp.cell_to_screen(p + offset))
                .collect()
        };
        let selected = overlay.selected.contains(&i);
        let resting = to_screen(gds::Point::default());

        let style = layers::style(layer);
        let layer_paths = paths
            .entry((style, layer))
            .or_insert_with(|| LayerPaths::new(style, overlay.highlighted_layers.contains(&layer)));
        layer_paths.add(style, &resting);
        if selected && overlay.move_anchor.is_some() {
            layer_paths.add(style, &to_screen(move_offset));
        }

        if selected {
            trace(&mut selection, to_screen(move_offset));
        } else if hovered == Some(i) {
            trace(&mut hover, resting);
        }
    }

    for ((_, layer), LayerPaths { fill, outline }) in paths {
        let highlighted = overlay.highlighted_layers.contains(&layer);
        if let Some(color) = colors::layer_fill_color(layer, highlighted)
            && let Ok(path) = fill.build()
        {
            window.paint_path(path, color);
        }
        if let Ok(path) = outline.build() {
            window.paint_path(path, colors::layer_outline_color(layer, highlighted));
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::point;

    fn square(size: f32) -> Vec<Point<Pixels>> {
        [(0., 0.), (size, 0.), (size, size), (0., size), (0., 0.)]
            .map(|(x, y)| point(px(x), px(y)))
            .to_vec()
    }

    #[test]
    fn cuts_are_crossed_corner_to_corner() {
        let open = &square(20.)[..4];
        let expected = Some([(open[0], open[2]), (open[1], open[3])]);
        assert_eq!(cross(open), expected);
        assert_eq!(cross(&square(20.)), expected);
    }

    #[test]
    fn small_or_irregular_cuts_are_not_crossed() {
        assert_eq!(cross(&square(4.)), None);
        assert_eq!(cross(&square(20.)[..3]), None);
        assert_eq!(cross(&[]), None);
    }
}
