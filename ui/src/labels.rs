use std::collections::HashSet;

use gds::{Element, Text};
use gpui_kit::{
    App, Bounds, Hsla, Pixels, Point, SharedString, Size, TextAlign, TextRun, Window, point, px,
    rgb, size,
};

use crate::{colors, painter::Overlay, viewport::Viewport};

const DEFAULT_SIZE_PX: f32 = 13.0;
const MIN_SIZE_PX: f32 = 10.0;
const MAX_SIZE_PX: f32 = 400.0;
const SHADOW_OFFSET_PX: f32 = 1.0;

pub fn paint(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    elements: &[Element],
    overlay: &Overlay,
) {
    for text in visible_texts(elements, &overlay.hidden_layers) {
        let color = if overlay.highlighted_layers.contains(&text.layer) {
            colors::layer_outline_color(text.layer)
        } else {
            rgb(colors::SELECTION)
        };
        paint_label(
            window,
            cx,
            bounds,
            vp,
            text,
            overlay.user_unit,
            color.into(),
        );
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

fn paint_label(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    text: &Text,
    user_unit: f64,
    color: Hsla,
) {
    let height = px(font_size(text.magnification, user_unit, vp.scale));
    let content: SharedString = text.text.replace(['\r', '\n'], " ").into();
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
        origin: label_origin(
            vp.cell_to_screen(text.position),
            size(label.width(), height),
            text.anchor(),
        ),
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

fn font_size(magnification: f64, user_unit: f64, scale: f32) -> f32 {
    if !(magnification > 0.0) || !(user_unit > 0.0) {
        return DEFAULT_SIZE_PX;
    }
    let size = (magnification / user_unit) as f32 * scale;
    size.round().clamp(MIN_SIZE_PX, MAX_SIZE_PX)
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
    fn font_size_scales_with_zoom_within_limits() {
        assert_eq!(font_size(0.2, 1e-4, 0.04), 80.);
        assert_eq!(font_size(0.2, 1e-4, 0.0001), MIN_SIZE_PX);
        assert_eq!(font_size(0.2, 1e-4, 10.), MAX_SIZE_PX);
        assert_eq!(font_size(0.2, 0., 1.), DEFAULT_SIZE_PX);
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
