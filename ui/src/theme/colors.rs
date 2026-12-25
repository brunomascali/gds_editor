use gpui_kit::{
    App, Rgba,
    component::{Theme, ThemeMode},
    rgb, rgba,
};

use crate::theme::{
    assets::FONT,
    layers::{self, LayerStyle},
};

pub const BACKGROUND: u32 = 0x000000;
pub const TOOLBAR: u32 = 0x0c0c0e;
pub const BOTTOMBAR: u32 = 0x0c0c0e;
pub const LEFTMENU: u32 = 0x0c0c0e;
pub const RIGHTMENU: u32 = 0x0c0c0e;
pub const ROW_HOVER: u32 = 0x17171a;
pub const ROW_SELECTED: u32 = 0x26262b;
pub const ROW_SELECTED_HOVER: u32 = 0x2e2e33;
pub const TOGGLE_HOVER: u32 = 0x34343a;
pub const TOGGLE_ACTIVE: u32 = 0x3f3f46;
pub const SELECTION: u32 = 0xf2f2f3;
pub const ACCENT: u32 = 0xe5a50a;
pub const ACCENT_TEXT: u32 = 0x0c0c0e;
const ACCENT_HOVER: u32 = 0xf2b92e;
const ACCENT_ACTIVE: u32 = 0xc98f06;
pub const HOVER: u32 = 0xf2f2f3;
const HOVER_ALPHA: u32 = 0x99;
pub const DRC_PASSED: u32 = 0x4ade80;
pub const DRC_FAILED: u32 = 0xf87171;
const DIM_ALPHA: u32 = 0xb0;
const LABEL_BACKING_ALPHA: u32 = 0xc0;
const AREA_ALPHA: u32 = 0x1a;
const ERASER_ALPHA: u32 = 0xb3;
const VIOLATION: u32 = 0xff0000;
const VIOLATION_ALPHA: u32 = 0x40;
pub const GRID: u32 = 0x3a3a40;
pub const BORDER: u32 = 0x26262b;
const MUTED_TEXT: u32 = 0x8e8e96;

const FALLBACK_LAYER_COLORS: [u32; 12] = [
    0x3b82f6, // blue
    0xef4444, // red
    0x22c55e, // green
    0xeab308, // yellow
    0xa855f7, // purple
    0x06b6d4, // cyan
    0xf97316, // orange
    0xec4899, // pink
    0x84cc16, // lime
    0x14b8a6, // teal
    0x8b5cf6, // violet
    0xf43f5e, // rose
];

const FILL_ALPHA: u32 = 0x33;
const FILL_HIGHLIGHT_ALPHA: u32 = 0x80;
const CUT_ALPHA: u32 = 0xd9;
const FRAME_ALPHA: u32 = 0x66;
const MIN_OUTLINE_LUMINANCE: f32 = 90.;
const CUT_MARK_CONTRAST: f32 = 0.45;

pub fn apply_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        let color = |hex| rgb(hex).into();

        theme.font_family = FONT.into();

        theme.background = color(BACKGROUND);
        theme.foreground = color(SELECTION);
        theme.muted_foreground = color(MUTED_TEXT);
        theme.popover = color(TOOLBAR);
        theme.popover_foreground = color(SELECTION);

        theme.border = color(BORDER);
        theme.input = color(BORDER);
        theme.title_bar_border = color(BORDER);
        theme.window_border = color(BORDER);

        theme.muted = color(ROW_HOVER);
        theme.accent = color(ROW_SELECTED);
        theme.accent_foreground = color(SELECTION);
        theme.list_active = color(ROW_SELECTED);
        theme.list_hover = color(ROW_HOVER);
        theme.secondary = color(ROW_HOVER);
        theme.secondary_hover = color(ROW_SELECTED);
        theme.secondary_active = color(ROW_SELECTED_HOVER);

        theme.button_primary = color(ACCENT);
        theme.button_primary_hover = color(ACCENT_HOVER);
        theme.button_primary_active = color(ACCENT_ACTIVE);
        theme.button_primary_foreground = color(ACCENT_TEXT);
        theme.ring = color(ACCENT);
        theme.drag_border = color(ACCENT);
        theme.scrollbar_thumb = color(TOGGLE_ACTIVE);
        theme.scrollbar_thumb_hover = color(MUTED_TEXT);
    });
}

pub fn layer_fill_color(layer: i16, highlighted: bool) -> Option<Rgba> {
    let alpha = match (layers::style(layer), highlighted) {
        (LayerStyle::Filled, false) => FILL_ALPHA,
        (LayerStyle::Filled, true) => FILL_HIGHLIGHT_ALPHA,
        (LayerStyle::Cut, false) => CUT_ALPHA,
        (LayerStyle::Cut, true) => 0xff,
        _ => return None,
    };
    Some(rgba((layer_rgb(layer) << 8) | alpha))
}

pub fn layer_outline_color(layer: i16, highlighted: bool) -> Rgba {
    let color = layer_rgb(layer);
    let (color, alpha) = match layers::style(layer) {
        LayerStyle::Cut => (contrasting(color), 0xff),
        LayerStyle::Frame if !highlighted => (color, FRAME_ALPHA),
        _ => (readable(color), 0xff),
    };
    rgba((color << 8) | alpha)
}

fn layer_rgb(layer: i16) -> u32 {
    layers::color(layer).unwrap_or_else(|| {
        let index = layer.rem_euclid(FALLBACK_LAYER_COLORS.len() as i16) as usize;
        FALLBACK_LAYER_COLORS[index]
    })
}

fn luminance(color: u32) -> f32 {
    let [_, r, g, b] = color.to_be_bytes().map(f32::from);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn mix(color: u32, target: f32, amount: f32) -> u32 {
    let [_, r, g, b] = color
        .to_be_bytes()
        .map(|channel| (channel as f32 + (target - channel as f32) * amount).round() as u8);
    u32::from_be_bytes([0, r, g, b])
}

fn readable(color: u32) -> u32 {
    let luminance = luminance(color);
    if luminance >= MIN_OUTLINE_LUMINANCE {
        return color;
    }
    let amount = (MIN_OUTLINE_LUMINANCE - luminance) / (255. - luminance);
    mix(color, 255., amount)
}

fn contrasting(color: u32) -> u32 {
    let target = if luminance(color) < 128. { 255. } else { 0. };
    mix(color, target, CUT_MARK_CONTRAST)
}

pub fn violation_color() -> Rgba {
    rgba((VIOLATION << 8) | VIOLATION_ALPHA)
}

pub fn violation_outline_color() -> Rgba {
    rgba((VIOLATION << 8) | 0xff)
}

pub fn label_backing_color() -> Rgba {
    rgba(BACKGROUND << 8 | LABEL_BACKING_ALPHA)
}

pub fn dim_color() -> Rgba {
    rgba(BACKGROUND << 8 | DIM_ALPHA)
}

pub fn area_color() -> Rgba {
    rgba((SELECTION << 8) | AREA_ALPHA)
}

pub fn eraser_color() -> Rgba {
    rgba((BACKGROUND << 8) | ERASER_ALPHA)
}

pub fn hover_color() -> Rgba {
    rgba((HOVER << 8) | HOVER_ALPHA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_outlines_are_lightened_and_bright_ones_kept() {
        assert!((luminance(readable(0x0000ff)) - MIN_OUTLINE_LUMINANCE).abs() < 1.);
        assert_eq!(readable(0x00cc66), 0x00cc66);
    }

    #[test]
    fn cut_marks_differ_from_their_fill() {
        assert!(luminance(contrasting(0x802626)) > luminance(0x802626) + 50.);
        assert!(luminance(contrasting(0xffff00)) < luminance(0xffff00) - 50.);
    }

    #[test]
    fn only_filled_layers_and_cuts_have_a_fill() {
        assert!(layer_fill_color(11, false).is_some());
        assert!(layer_fill_color(10, false).is_some());
        for layer in [2, 3, 4, 5, 235] {
            assert!(layer_fill_color(layer, true).is_none());
        }
    }
}
