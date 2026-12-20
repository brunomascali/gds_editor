use std::collections::{BTreeMap, HashSet};

use gds::Element;
use gpui_kit::{PathBuilder, Pixels, Point, Window, px, rgb};

use crate::{colors, grid, viewport::Viewport};

const SELECTION_WIDTH_PX: f32 = 2.0;
const HOVER_WIDTH_PX: f32 = 1.5;

#[derive(Debug, Clone, Default)]
pub struct Overlay {
    pub selected: HashSet<usize>,
    pub hovered: Option<usize>,
    pub move_anchor: Option<gds::Point>,
    pub user_unit: f64,
}

pub fn paint_cell(window: &mut Window, vp: &Viewport, elements: &[Element], overlay: &Overlay) {
    let move_offset = overlay
        .move_anchor
        .map(|anchor| {
            grid::snap(
                vp.screen_to_cell(window.mouse_position()) - anchor,
                grid::step(vp.scale, overlay.user_unit),
            )
        })
        .unwrap_or_default();
    let hovered = overlay.hovered.filter(|i| !overlay.selected.contains(i));

    let mut layers: BTreeMap<i16, PathBuilder> = BTreeMap::new();
    let mut selection = PathBuilder::stroke(px(SELECTION_WIDTH_PX));
    let mut hover = PathBuilder::stroke(px(HOVER_WIDTH_PX));

    for (i, element) in elements.iter().enumerate() {
        let Element::Boundary(boundary) = element else {
            continue;
        };
        let to_screen = |offset: gds::Point| {
            boundary
                .coordinates
                .iter()
                .map(move |&p| vp.cell_to_screen(p + offset))
        };

        let fill = layers
            .entry(boundary.layer)
            .or_insert_with(PathBuilder::fill);
        trace(fill, to_screen(gds::Point::default()));

        if overlay.selected.contains(&i) {
            if overlay.move_anchor.is_some() {
                trace(fill, to_screen(move_offset));
            }
            trace(&mut selection, to_screen(move_offset));
        } else if hovered == Some(i) {
            trace(&mut hover, to_screen(gds::Point::default()));
        }
    }

    for (layer, path) in layers {
        if let Ok(path) = path.build() {
            window.paint_path(path, colors::layer_color(layer));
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
