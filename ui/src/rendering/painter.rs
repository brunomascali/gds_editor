use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

use gds::{Boundary, Edge, EdgeRelation, Element, Rect};
use gpui_kit::{
    BorderStyle, Bounds, FillOptions, FillRule, PathBuilder, PathStyle, Pixels, Point, Rgba,
    Window, fill, outline, point, px, rgb,
};

use crate::{
    rendering::viewport::Viewport,
    theme::{
        colors,
        layers::{self, LayerStyle},
    },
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
const FOCUS_MARGIN_PX: f32 = 10.0;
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
    pub only_labels: Option<Arc<HashSet<usize>>>,
}

pub trait Pen: Default {
    fn move_to(&mut self, to: Point<Pixels>);
    fn line_to(&mut self, to: Point<Pixels>);
    fn close(&mut self);
}

impl Pen for PathBuilder {
    fn move_to(&mut self, to: Point<Pixels>) {
        PathBuilder::move_to(self, to);
    }

    fn line_to(&mut self, to: Point<Pixels>) {
        PathBuilder::line_to(self, to);
    }

    fn close(&mut self) {
        PathBuilder::close(self);
    }
}

pub trait Surface {
    type Path: Pen;

    fn fill(&mut self, path: Self::Path, color: Rgba);
    fn stroke(&mut self, path: Self::Path, width: f32, dash: Option<[f32; 2]>, color: Rgba);
}

impl Surface for Window {
    type Path = PathBuilder;

    fn fill(&mut self, path: PathBuilder, color: Rgba) {
        let style = PathStyle::Fill(FillOptions {
            fill_rule: FillRule::NonZero,
        });
        if let Ok(path) = path.with_style(style).build() {
            self.paint_path(path, color);
        }
    }

    fn stroke(&mut self, path: PathBuilder, width: f32, dash: Option<[f32; 2]>, color: Rgba) {
        let path = path.with_style(PathBuilder::stroke(px(width)).style);
        let path = match dash {
            Some(dash) => path.dash_array(&dash.map(px)),
            None => path,
        };
        if let Ok(path) = path.build() {
            self.paint_path(path, color);
        }
    }
}

struct LayerPaths<P> {
    fill: P,
    outline: P,
    straight_outline: P,
    outline_width: f32,
}

impl<P: Pen> LayerPaths<P> {
    fn new(highlighted: bool) -> Self {
        Self {
            fill: P::default(),
            outline: P::default(),
            straight_outline: P::default(),
            outline_width: if highlighted {
                LAYER_HIGHLIGHT_WIDTH_PX
            } else {
                LAYER_OUTLINE_WIDTH_PX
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
        let bars = (style != LayerStyle::Dashed)
            .then(|| outline_bars(points, self.outline_width))
            .flatten();
        match bars {
            Some(bars) => {
                for (min, max) in bars {
                    trace(&mut self.straight_outline, rectangle(min, max));
                }
            }
            None => trace(&mut self.outline, points.iter().copied()),
        }
        if style == LayerStyle::Cut {
            for (from, to) in cross(points).into_iter().flatten() {
                segment(&mut self.outline, from, to);
            }
        }
    }

    fn paint(
        mut self,
        surface: &mut impl Surface<Path = P>,
        style: LayerStyle,
        layer: i16,
        highlighted: bool,
    ) {
        if let Some(color) = colors::layer_fill_color(layer, highlighted) {
            surface.fill(std::mem::take(&mut self.fill), color);
        }
        self.paint_outline(surface, style, layer, highlighted);
    }

    fn paint_outline(
        self,
        surface: &mut impl Surface<Path = P>,
        style: LayerStyle,
        layer: i16,
        highlighted: bool,
    ) {
        let color = colors::layer_outline_color(layer, highlighted);
        let dash = (style == LayerStyle::Dashed).then_some(LAYER_DASH_PX);
        surface.fill(self.straight_outline, color);
        surface.stroke(self.outline, self.outline_width, dash, color);
    }
}

pub fn rectangle(min: Point<Pixels>, max: Point<Pixels>) -> [Point<Pixels>; 4] {
    [min, point(max.x, min.y), max, point(min.x, max.y)]
}

fn outline_bars(points: &[Point<Pixels>], width: f32) -> Option<Vec<Segment>> {
    let half = point(px(width / 2.), px(width / 2.));
    let bar = |a: Point<Pixels>, b: Point<Pixels>| {
        (
            point(a.x.min(b.x), a.y.min(b.y)) - half,
            point(a.x.max(b.x), a.y.max(b.y)) + half,
        )
    };
    let corners = match points {
        [corners @ .., last] if corners.first() == Some(last) => corners,
        corners => corners,
    };
    let next = corners.iter().cycle().skip(1);
    if corners.is_empty()
        || !corners
            .iter()
            .zip(next)
            .all(|(a, b)| a.x == b.x || a.y == b.y)
    {
        return None;
    }
    if let &[a, _, c, _] = corners {
        let size = c - a;
        if size.x.abs().min(size.y.abs()) <= px(width) {
            return Some(vec![bar(a, c)]);
        }
    }
    let next = corners.iter().cycle().skip(1);
    Some(corners.iter().zip(next).map(|(&a, &b)| bar(a, b)).collect())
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

type PathsByLayer<P> = BTreeMap<(LayerStyle, i16), LayerPaths<P>>;

fn add_shape<P: Pen>(
    paths: &mut PathsByLayer<P>,
    layer: i16,
    points: &[Point<Pixels>],
    highlighted_layers: &HashSet<i16>,
) {
    let style = layers::style(layer);
    paths
        .entry((style, layer))
        .or_insert_with(|| LayerPaths::new(highlighted_layers.contains(&layer)))
        .add(style, points);
}

fn paint_layers<S: Surface>(
    surface: &mut S,
    paths: PathsByLayer<S::Path>,
    highlighted_layers: &HashSet<i16>,
) {
    for ((style, layer), layer_paths) in paths {
        layer_paths.paint(surface, style, layer, highlighted_layers.contains(&layer));
    }
}

fn to_screen(vp: &Viewport, boundary: &Boundary) -> Vec<Point<Pixels>> {
    boundary
        .coordinates
        .iter()
        .map(|&p| vp.cell_to_screen(p))
        .collect()
}

fn is_on_screen(points: &[Point<Pixels>], bounds: Bounds<Pixels>) -> bool {
    let (min, max) = (bounds.origin, bounds.bottom_right());
    points.iter().any(|p| p.x >= min.x)
        && points.iter().any(|p| p.x <= max.x)
        && points.iter().any(|p| p.y >= min.y)
        && points.iter().any(|p| p.y <= max.y)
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

pub fn paint_outlines(window: &mut Window, vp: &Viewport, shapes: &[Boundary]) {
    let mut paths = PathsByLayer::new();
    for shape in shapes {
        let points = to_screen(vp, shape);
        add_shape(&mut paths, shape.layer, &points, &HashSet::new());
    }
    for ((style, layer), layer_paths) in paths {
        layer_paths.paint_outline(window, style, layer, false);
    }
}

pub fn paint_net(window: &mut Window, bounds: Bounds<Pixels>, vp: &Viewport, shapes: &[Boundary]) {
    window.paint_quad(fill(bounds, colors::dim_color()));
    let layers = shapes.iter().map(|shape| shape.layer).collect();
    let mut paths = PathsByLayer::new();
    for shape in shapes {
        let points = to_screen(vp, shape);
        if is_on_screen(&points, bounds) {
            add_shape(&mut paths, shape.layer, &points, &layers);
        }
    }
    paint_layers(window, paths, &layers);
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

pub fn paint_shapes<S: Surface>(
    surface: &mut S,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    elements: &[Element],
    overlay: &Overlay,
) {
    let mut paths = PathsByLayer::new();
    for (i, element) in elements.iter().enumerate() {
        let Element::Boundary(boundary) = element else {
            continue;
        };
        if overlay.hidden_layers.contains(&boundary.layer) || overlay.lifted.contains(&i) {
            continue;
        }
        let points = to_screen(vp, boundary);
        if is_on_screen(&points, bounds) {
            add_shape(
                &mut paths,
                boundary.layer,
                &points,
                &overlay.highlighted_layers,
            );
        }
    }
    paint_layers(surface, paths, &overlay.highlighted_layers);
}

pub fn paint_marks(window: &mut Window, vp: &Viewport, elements: &[Element], overlay: &Overlay) {
    let outlines = |indices: &mut dyn Iterator<Item = usize>| {
        let mut path = PathBuilder::default();
        for i in indices.filter(|i| !overlay.lifted.contains(i)) {
            if let Some(Element::Boundary(boundary)) = elements.get(i)
                && !overlay.hidden_layers.contains(&boundary.layer)
            {
                trace(&mut path, to_screen(vp, boundary));
            }
        }
        path
    };
    let hovered = overlay.hovered.filter(|i| !overlay.selected.contains(i));
    let hover = outlines(&mut hovered.into_iter());
    let selection = outlines(&mut overlay.selected.iter().copied());
    window.stroke(hover, HOVER_WIDTH_PX, None, colors::hover_color());
    window.stroke(selection, SELECTION_WIDTH_PX, None, rgb(colors::SELECTION));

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

pub fn paint_focus(window: &mut Window, vp: &Viewport, area: &Rect) {
    let frame = Bounds::from_corners(
        vp.cell_to_screen(gds::Point::new(area.min.x, area.max.y)),
        vp.cell_to_screen(gds::Point::new(area.max.x, area.min.y)),
    )
    .dilate(px(FOCUS_MARGIN_PX));
    window.paint_quad(outline(frame, rgb(colors::ACCENT), BorderStyle::Solid));
}

pub fn segment(path: &mut impl Pen, from: Point<Pixels>, to: Point<Pixels>) {
    path.move_to(from);
    path.line_to(to);
}

pub fn trace(path: &mut impl Pen, points: impl IntoIterator<Item = Point<Pixels>>) {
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
    fn shapes_outside_the_canvas_are_not_painted() {
        let canvas = Bounds::from_corners(point(px(100.), px(100.)), point(px(200.), px(200.)));
        let at = |x: f32, y: f32| {
            let points: Vec<_> = square(20.)
                .into_iter()
                .map(|p| p + point(px(x), px(y)))
                .collect();
            is_on_screen(&points, canvas)
        };
        assert!(at(150., 150.));
        assert!(at(90., 190.));
        assert!(!at(50., 150.));
        assert!(!at(150., 210.));
        assert!(is_on_screen(&square(500.), canvas));
    }

    #[test]
    fn an_outline_covers_half_its_width_on_both_sides() {
        let corner = |x: f32, y: f32| point(px(x), px(y));
        assert_eq!(
            outline_bars(&square(10.), 2.),
            Some(vec![
                (corner(-1., -1.), corner(11., 1.)),
                (corner(9., -1.), corner(11., 11.)),
                (corner(-1., 9.), corner(11., 11.)),
                (corner(-1., -1.), corner(1., 11.)),
            ])
        );
    }

    #[test]
    fn the_outline_of_a_tiny_square_is_solid() {
        let corner = |x: f32, y: f32| point(px(x), px(y));
        assert_eq!(
            outline_bars(&square(1.), 1.),
            Some(vec![(corner(-0.5, -0.5), corner(1.5, 1.5))])
        );
    }

    #[test]
    fn slanted_shapes_have_no_straight_outline() {
        let triangle = [(0., 0.), (10., 0.), (0., 10.)].map(|(x, y)| point(px(x), px(y)));
        assert_eq!(outline_bars(&triangle, 1.), None);
        assert_eq!(outline_bars(&[], 1.), None);
    }

    #[test]
    fn small_or_irregular_cuts_are_not_crossed() {
        assert_eq!(cross(&square(4.)), None);
        assert_eq!(cross(&square(20.)[..3]), None);
        assert_eq!(cross(&[]), None);
    }
}
