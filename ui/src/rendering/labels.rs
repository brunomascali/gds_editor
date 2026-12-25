use std::collections::HashSet;

use gds::{Element, Text, Transform};
use gpui_kit::{
    App, BorderStyle, Bounds, Hsla, Pixels, Point, SharedString, Size, TextAlign, TextRun, Window,
    fill, outline, point, px, rgb, size,
};

use crate::{
    rendering::{painter::Overlay, viewport::Viewport},
    theme::colors,
};

const SIZE_PX: f32 = 12.0;
const MIN_DRAWN_SIZE_PX: f32 = 4.0;
const MIN_BACKED_SIZE_PX: f32 = 24.0;
const OFF_SCREEN_MARGIN_PX: f32 = 200.0;
const SHADOW_OFFSET_PX: f32 = 1.0;
const FRAME_MARGIN_PX: f32 = 3.0;
const BACKING_RADIUS_PX: f32 = 2.0;
const CENTERED: u16 = 0b0101;

pub struct Label {
    pub position: Point<Pixels>,
    pub anchor: (f32, f32),
    pub text: String,
    pub color: Hsla,
    pub has_backing: bool,
}

pub fn new_label(cell: &gds::Cell, layer: i16, text: String, position: gds::Point) -> Text {
    let magnification = cell.elements.iter().find_map(|element| match element {
        Element::Text(text) => Some(text.transform.magnification),
        _ => None,
    });
    Text {
        layer,
        text,
        position,
        presentation: CENTERED,
        transform: Transform {
            magnification: magnification.unwrap_or(1.),
            ..Default::default()
        },
        ..Default::default()
    }
}

impl Label {
    fn new(text: &Text, position: Point<Pixels>, color: Hsla, has_backing: bool) -> Self {
        Self {
            position,
            anchor: text.anchor(),
            text: text.text.replace(['\r', '\n'], " "),
            color,
            has_backing,
        }
    }
}

pub fn paint(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    elements: &[Element],
    overlay: &Overlay,
) -> Vec<(usize, Bounds<Pixels>)> {
    let mut areas = vec![];
    if !overlay.show_labels {
        return areas;
    }
    for (index, text) in visible_texts(elements, &overlay.hidden_layers) {
        let is_left_out = overlay
            .only_labels
            .as_ref()
            .is_some_and(|only| !only.contains(&index));
        if is_left_out || overlay.lifted.contains(&index) {
            continue;
        }
        let drawn_size = drawn_size(text.transform.magnification, overlay.user_unit, vp.scale);
        if drawn_size < MIN_DRAWN_SIZE_PX {
            continue;
        }
        let position = vp.cell_to_screen(text.position);
        if !bounds.dilate(px(OFF_SCREEN_MARGIN_PX)).contains(&position) {
            continue;
        }
        let color = if overlay.highlighted_layers.contains(&text.layer) {
            colors::layer_outline_color(text.layer, true)
        } else {
            rgb(colors::SELECTION)
        };
        let label = Label::new(
            text,
            position,
            color.into(),
            drawn_size >= MIN_BACKED_SIZE_PX,
        );
        let Some(area) = paint_label(window, cx, bounds, label) else {
            continue;
        };
        let area = area.dilate(px(FRAME_MARGIN_PX));
        if overlay.selected.contains(&index) {
            paint_frame(window, area, rgb(colors::SELECTION).into());
        } else if overlay.hovered == Some(index) {
            paint_frame(window, area, colors::hover_color().into());
        }
        areas.push((index, area));
    }
    areas
}

pub fn paint_moving(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    texts: &[Text],
) {
    let color = rgb(colors::SELECTION).into();
    for text in texts {
        let label = Label::new(text, vp.cell_to_screen(text.position), color, true);
        if let Some(area) = paint_label(window, cx, bounds, label) {
            paint_frame(window, area.dilate(px(FRAME_MARGIN_PX)), color);
        }
    }
}

fn paint_frame(window: &mut Window, area: Bounds<Pixels>, color: Hsla) {
    window.paint_quad(outline(area, color, BorderStyle::Solid));
}

fn visible_texts<'a>(
    elements: &'a [Element],
    hidden_layers: &'a HashSet<i16>,
) -> impl Iterator<Item = (usize, &'a Text)> {
    elements
        .iter()
        .enumerate()
        .filter_map(|(index, element)| match element {
            Element::Text(text)
                if !text.text.is_empty() && !hidden_layers.contains(&text.layer) =>
            {
                Some((index, text))
            }
            _ => None,
        })
}

pub fn paint_label(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    label: Label,
) -> Option<Bounds<Pixels>> {
    let Label {
        position,
        anchor,
        text,
        color,
        has_backing,
    } = label;
    let height = px(SIZE_PX);
    let content: SharedString = text.into();
    let font = window.text_style().font();
    let shape = |color: Hsla, window: &Window| {
        let run = TextRun {
            len: content.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(content.clone(), height, &[run], None)
    };

    let label = shape(color, window);
    let area = Bounds {
        origin: label_origin(position, size(label.width(), height), anchor),
        size: size(label.width(), height),
    };
    if !area.intersects(&bounds) {
        return None;
    }

    let mut lines = vec![(label, area.origin)];
    if has_backing {
        let backing = area.dilate(px(FRAME_MARGIN_PX));
        window.paint_quad(
            fill(backing, colors::label_backing_color()).corner_radii(px(BACKING_RADIUS_PX)),
        );
    } else {
        let offset = point(px(SHADOW_OFFSET_PX), px(SHADOW_OFFSET_PX));
        let shadow = shape(rgb(colors::BACKGROUND).into(), window);
        lines.insert(0, (shadow, area.origin + offset));
    }
    for (line, origin) in lines {
        if let Err(error) = line.paint(origin, height, TextAlign::Left, None, window, cx) {
            eprintln!("Error painting label {content}: {error}");
        }
    }
    Some(area)
}

fn drawn_size(magnification: f64, user_unit: f64, scale: f32) -> f32 {
    if magnification > 0.0 && user_unit > 0.0 {
        (magnification / user_unit) as f32 * scale
    } else {
        f32::INFINITY
    }
}

fn label_origin(
    position: Point<Pixels>,
    size: Size<Pixels>,
    (horizontal, vertical): (f32, f32),
) -> Point<Pixels> {
    point(
        position.x - size.width * horizontal,
        position.y - size.height * vertical,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(layer: i16, text: &str) -> Element {
        Element::Text(Text {
            layer,
            text: text.into(),
            ..Default::default()
        })
    }

    #[test]
    fn labels_disappear_when_zoomed_far_out() {
        assert!(drawn_size(0.2, 1e-4, 0.04) >= MIN_DRAWN_SIZE_PX);
        assert!(drawn_size(0.2, 1e-4, 0.001) < MIN_DRAWN_SIZE_PX);
        assert!(drawn_size(0.2, 0., 0.001) >= MIN_DRAWN_SIZE_PX);
    }

    #[test]
    fn label_origin_applies_the_anchor() {
        let position = point(px(100.), px(50.));
        let label = size(px(40.), px(10.));
        assert_eq!(label_origin(position, label, (0., 0.)), position);
        assert_eq!(
            label_origin(position, label, (0.5, 0.5)),
            point(px(80.), px(45.))
        );
        assert_eq!(
            label_origin(position, label, (1., 1.)),
            point(px(60.), px(40.))
        );
    }

    #[test]
    fn hidden_layers_and_empty_texts_are_skipped() {
        let elements = [text(11, "A1"), text(63, "note"), text(11, "")];
        let hidden = HashSet::from([63]);
        let shown: Vec<_> = visible_texts(&elements, &hidden)
            .map(|(index, text)| (index, text.text.as_str()))
            .collect();
        assert_eq!(shown, [(0, "A1")]);
    }

    #[test]
    fn a_new_label_is_centered_and_as_big_as_the_others() {
        let mut cell = gds::Cell::default();
        let position = gds::Point::new(25, 50);
        let label = new_label(&cell, 11, "A".into(), position);
        assert_eq!((label.anchor(), label.position), ((0.5, 0.5), position));
        assert_eq!(label.transform.magnification, 1.);

        let mut other = label.clone();
        other.transform.magnification = 0.2;
        cell.elements.push(other.into());
        let label = new_label(&cell, 11, "B".into(), position);
        assert_eq!(label.transform.magnification, 0.2);
    }
}
