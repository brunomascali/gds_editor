use std::collections::HashSet;

use gds::{Element, Text};
use gpui_kit::{
    App, Bounds, Hsla, Pixels, Point, SharedString, Size, TextAlign, TextRun, Window, point, px,
    rgb, size,
};

use crate::{colors, painter::Overlay, viewport::Viewport};

const SIZE_PX: f32 = 12.0;
const MIN_DRAWN_SIZE_PX: f32 = 4.0;
const OFF_SCREEN_MARGIN_PX: f32 = 200.0;
const SHADOW_OFFSET_PX: f32 = 1.0;

pub struct Label {
    pub position: Point<Pixels>,
    pub anchor: (f32, f32),
    pub text: String,
    pub color: Hsla,
}

pub fn paint(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    elements: &[Element],
    overlay: &Overlay,
) {
    if !overlay.show_labels {
        return;
    }
    for text in visible_texts(elements, &overlay.hidden_layers) {
        if is_too_small(text.transform.magnification, overlay.user_unit, vp.scale) {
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
        let label = Label {
            position,
            anchor: text.anchor(),
            text: text.text.replace(['\r', '\n'], " "),
            color: color.into(),
        };
        paint_label(window, cx, bounds, label);
    }
}

fn visible_texts<'a>(
    elements: &'a [Element],
    hidden_layers: &'a HashSet<i16>,
) -> impl Iterator<Item = &'a Text> {
    elements.iter().filter_map(|element| match element {
        Element::Text(text) if !text.text.is_empty() && !hidden_layers.contains(&text.layer) => {
            Some(text)
        }
        _ => None,
    })
}

pub fn paint_label(window: &mut Window, cx: &mut App, bounds: Bounds<Pixels>, label: Label) {
    let Label {
        position,
        anchor,
        text,
        color,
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
        return;
    }

    let shadow = shape(rgb(colors::BACKGROUND).into(), window);
    let shadow_origin = area.origin + point(px(SHADOW_OFFSET_PX), px(SHADOW_OFFSET_PX));
    for (line, origin) in [(shadow, shadow_origin), (label, area.origin)] {
        if let Err(error) = line.paint(origin, height, TextAlign::Left, None, window, cx) {
            eprintln!("Error painting label {content}: {error}");
        }
    }
}

fn is_too_small(magnification: f64, user_unit: f64, scale: f32) -> bool {
    magnification > 0.0
        && user_unit > 0.0
        && ((magnification / user_unit) as f32 * scale) < MIN_DRAWN_SIZE_PX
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
        assert!(!is_too_small(0.2, 1e-4, 0.04));
        assert!(is_too_small(0.2, 1e-4, 0.001));
        assert!(!is_too_small(0.2, 0., 0.001));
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
            .map(|text| text.text.as_str())
            .collect();
        assert_eq!(shown, ["A1"]);
    }
}
