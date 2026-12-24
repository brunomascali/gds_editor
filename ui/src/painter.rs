use std::collections::{BTreeMap, HashSet};

use gds::{Boundary, Edge, EdgeRelation, Element, Rect};
use gpui_kit::{
    BorderStyle, Bounds, FillOptions, FillRule, PathBuilder, PathStyle, Pixels, Point, Rgba,
    Window, fill, outline, px, rgb,
};

use crate::{
    colors,
    layers::{self, LayerStyle},
    viewport::Viewport,
};

const SELECTION_WIDTH_PX: f32 = 2.0;
const HOVER_WIDTH_PX: f32 = 1.5;
const GRIP_WIDTH_PX: f32 = 4.0;
const LAYER_OUTLINE_WIDTH_PX: f32 = 1.0;
const LAYER_HIGHLIGHT_WIDTH_PX: f32 = 2.0;
const LAYER_DASH_PX: [f32; 2] = [6.0, 4.0];
const MIN_CROSSED_SIZE_PX: f32 = 8.0;
const ERASER_WIDTH_PX: f32 = 1.5;
const ERASER_DASH_PX: [f32; 2] = [5.0, 4.0];
const VIOLATION_EDGE_WIDTH_PX: f32 = 2.0;
const VIOLATION_SIDE_WIDTH_PX: f32 = 1.0;
const VIOLATION_SIDE_DASH_PX: [f32; 2] = [4.0, 3.0];

#[derive(Debug, Clone, Default)]
pub struct Overlay {
    pub selected: HashSet<usize>,
    pub hovered: Option<usize>,
    pub hidden_layers: HashSet<i16>,
    pub highlighted_layers: HashSet<i16>,
    pub lifted: HashSet<usize>,
    pub grip: Option<Edge>,
    pub user_unit: f64,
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
            fill: PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
                fill_rule: FillRule::NonZero,
            })),
            outline: match style {
                LayerStyle::Dashed => outline.dash_array(&LAYER_DASH_PX.map(px)),
                _ => outline,
            },
        }
    }

    fn add(&mut self, style: LayerStyle, points: &[Point<Pixels>]) {
        if matches!(style, LayerStyle::Filled | LayerStyle::Cut) {
            if is_reversed(points) {
                trace(&mut self.fill, points.iter().rev().copied());
            } else {
                trace(&mut self.fill, points.iter().copied());
            }
        }
        trace(&mut self.outline, points.iter().copied());
        if style == LayerStyle::Cut {
            for (from, to) in cross(points).into_iter().flatten() {
                segment(&mut self.outline, from, to);
            }
        }
    }

    fn paint(self, window: &mut Window, layer: i16, highlighted: bool) {
        if let Some(color) = colors::layer_fill_color(layer, highlighted)
            && let Ok(path) = self.fill.build()
        {
            window.paint_path(path, color);
        }
        if let Ok(path) = self.outline.build() {
            window.paint_path(path, colors::layer_outline_color(layer, highlighted));
        }
    }
}

fn is_reversed(points: &[Point<Pixels>]) -> bool {
    let Some(&origin) = points.first() else {
        return false;
    };
    let twice_area: f32 = points
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0] - origin, pair[1] - origin);
            a.x.as_f32() * b.y.as_f32() - b.x.as_f32() * a.y.as_f32()
        })
        .sum();
    twice_area < 0.
}

type PathsByLayer = BTreeMap<(LayerStyle, i16), LayerPaths>;

fn add_shape(
    paths: &mut PathsByLayer,
    layer: i16,
    points: &[Point<Pixels>],
    highlighted_layers: &HashSet<i16>,
) {
    let style = layers::style(layer);
    paths
        .entry((style, layer))
        .or_insert_with(|| LayerPaths::new(style, highlighted_layers.contains(&layer)))
        .add(style, points);
}

fn paint_layers(window: &mut Window, paths: PathsByLayer, highlighted_layers: &HashSet<i16>) {
    for ((_, layer), layer_paths) in paths {
        layer_paths.paint(window, layer, highlighted_layers.contains(&layer));
    }
}

fn to_screen(vp: &Viewport, boundary: &Boundary) -> Vec<Point<Pixels>> {
    boundary
        .coordinates
        .iter()
        .map(|&p| vp.cell_to_screen(p))
        .collect()
}

pub fn paint_placement(
    window: &mut Window,
    vp: &Viewport,
    shapes: &[Boundary],
    highlighted_layers: &HashSet<i16>,
    outline: Option<u32>,
) {
    let mut paths = PathsByLayer::new();
    let mut selection = PathBuilder::stroke(px(SELECTION_WIDTH_PX));
    for shape in shapes {
        let points = to_screen(vp, shape);
        add_shape(&mut paths, shape.layer, &points, highlighted_layers);
        if outline.is_some() {
            trace(&mut selection, points);
        }
    }
    paint_layers(window, paths, highlighted_layers);
    if let Some(color) = outline
        && !shapes.is_empty()
        && let Ok(path) = selection.build()
    {
        window.paint_path(path, rgb(color));
    }
}

pub fn paint_area(window: &mut Window, vp: &Viewport, area: &Rect) {
    let area = Bounds::from_corners(
        vp.cell_to_screen(gds::Point::new(area.min.x, area.max.y)),
        vp.cell_to_screen(gds::Point::new(area.max.x, area.min.y)),
    );
    window.paint_quad(fill(area, colors::area_color()));
    window.paint_quad(outline(area, rgb(colors::SELECTION), BorderStyle::Dashed));
}

pub fn paint_eraser(window: &mut Window, vp: &Viewport, shapes: &[Boundary]) {
    for shape in shapes {
        let points = to_screen(vp, shape);
        let mut fill = PathBuilder::fill();
        let mut outline =
            PathBuilder::stroke(px(ERASER_WIDTH_PX)).dash_array(&ERASER_DASH_PX.map(px));
        trace(&mut fill, points.iter().copied());
        trace(&mut outline, points);
        for (path, color) in [
            (fill, colors::eraser_color()),
            (outline, rgb(colors::SELECTION)),
        ] {
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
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
    let hovered = overlay.hovered.filter(|i| !overlay.selected.contains(i));

    let mut paths = PathsByLayer::new();
    let mut selection = PathBuilder::stroke(px(SELECTION_WIDTH_PX));
    let mut hover = PathBuilder::stroke(px(HOVER_WIDTH_PX));

    for (i, element) in elements.iter().enumerate() {
        let Element::Boundary(boundary) = element else {
            continue;
        };
        let layer = boundary.layer;
        if overlay.hidden_layers.contains(&layer) || overlay.lifted.contains(&i) {
            continue;
        }
        let points = to_screen(vp, boundary);
        add_shape(&mut paths, layer, &points, &overlay.highlighted_layers);

        if overlay.selected.contains(&i) {
            trace(&mut selection, points);
        } else if hovered == Some(i) {
            trace(&mut hover, points);
        }
    }

    paint_layers(window, paths, &overlay.highlighted_layers);

    if hovered.is_some()
        && let Ok(path) = hover.build()
    {
        window.paint_path(path, colors::hover_color());
    }

    if !overlay.selected.is_subset(&overlay.lifted)
        && let Ok(path) = selection.build()
    {
        window.paint_path(path, rgb(colors::SELECTION));
    }

    if let Some(side) = overlay.grip {
        let mut grip = PathBuilder::stroke(px(GRIP_WIDTH_PX));
        segment(
            &mut grip,
            vp.cell_to_screen(side.start),
            vp.cell_to_screen(side.end),
        );
        if let Ok(path) = grip.build() {
            window.paint_path(path, rgb(colors::ACCENT));
        }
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

pub fn segment(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>) {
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
    fn direction_does_not_depend_on_position_or_closing_point() {
        let offset = point(px(500.), px(-300.));
        let mut points: Vec<_> = square(20.).into_iter().map(|p| p + offset).collect();
        assert!(!is_reversed(&points));
        assert!(!is_reversed(&points[..4]));
        points.reverse();
        assert!(is_reversed(&points));
        assert!(is_reversed(&points[..4]));
    }

    #[test]
    fn small_or_irregular_cuts_are_not_crossed() {
        assert_eq!(cross(&square(4.)), None);
        assert_eq!(cross(&square(20.)[..3]), None);
        assert_eq!(cross(&[]), None);
    }
}
