//! Colors and visibility of layers and label groups.

use egui::{Color32, ecolor::Hsva};

use crate::{lyp::LayerProps, scene::LayerKey};

pub struct LayerStyle {
    /// From the `.lyp` file, if it names the layer.
    pub name: Option<String>,
    pub fill: Color32,
    pub outline: Color32,
    pub visible: bool,
    /// One flag per polygon of the layer (parallel to `LayerGeometry::outlines`).
    pub shapes_visible: Vec<bool>,
}

/// Opacity of layer fills, so overlapping layers stay visible.
const FILL_ALPHA: u8 = 80;

pub(crate) fn fill_from(c: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), FILL_ALPHA)
}

impl LayerStyle {
    /// Style from the `.lyp` entry for the layer if there is one, else a
    /// built-in color spread by layer number.
    pub(super) fn new(key: LayerKey, shape_count: usize, props: Option<&LayerProps>) -> Self {
        let mut style = Self {
            name: None,
            fill: Color32::TRANSPARENT,
            outline: Color32::TRANSPARENT,
            visible: true,
            shapes_visible: vec![true; shape_count],
        };
        style.apply(key, props);
        style
    }

    /// Sets name, colors and visibility; per-polygon visibility is kept.
    pub(super) fn apply(&mut self, key: LayerKey, props: Option<&LayerProps>) {
        let hue = (key.layer as f32 * 0.618_034 + key.datatype as f32 * 0.1).fract();
        let builtin: Color32 = Hsva::new(hue, 0.65, 0.95, 1.0).into();
        let (frame, fill) = match props {
            // Either color stands in for the other if the file gives only one.
            Some(p) => (p.frame.or(p.fill), p.fill.or(p.frame)),
            None => (None, None),
        };
        self.name = props.and_then(|p| p.name.clone());
        self.outline = frame.unwrap_or(builtin);
        self.fill = fill_from(fill.unwrap_or(builtin));
        self.visible = props.is_none_or(|p| p.visible);
    }
}

/// Color and visibility of one group of labels (one text type).
pub struct LabelGroupStyle {
    pub color: Color32,
    pub visible: bool,
}

impl LabelGroupStyle {
    pub(super) fn default_for(text_type: i16) -> Self {
        // Light colors, spread by text type, so labels read on dark backgrounds.
        let hue = (0.15 + text_type as f32 * 0.618_034).fract();
        Self {
            color: Hsva::new(hue, 0.35, 1.0, 1.0).into(),
            visible: true,
        }
    }
}
