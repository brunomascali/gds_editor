use gpui_kit::{Rgba, rgba};

use crate::layers;

pub const BACKGROUND: u32 = 0x1e1f22;
pub const TOOLBAR: u32 = 0x2b2d30;
pub const BOTTOMBAR: u32 = 0x2b2d30;
pub const LEFTMENU: u32 = 0x2b2d30;
pub const RIGHTMENU: u32 = 0x2b2d30;
pub const ROW_HOVER: u32 = 0x242629;
pub const ROW_SELECTED: u32 = 0x3f444b;
pub const ROW_SELECTED_HOVER: u32 = 0x363a40;
pub const TOGGLE_HOVER: u32 = 0x1b1c1e;
pub const TOGGLE_ACTIVE: u32 = 0x141516;
pub const SELECTION: u32 = 0xdfe1e5;
pub const HOVER: u32 = 0xdfe1e5;
const HOVER_ALPHA: u32 = 0x99;
pub const DRC_PASSED: u32 = 0x4ade80;
pub const DRC_FAILED: u32 = 0xf87171;
const VIOLATION: u32 = 0xff0000;
const VIOLATION_ALPHA: u32 = 0x40;
pub const GRID: u32 = 0x3c3f44;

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

const LAYER_ALPHA: u32 = 0x66;
const LAYER_HIGHLIGHT_ALPHA: u32 = 0xb3;

pub fn layer_color(layer: i16) -> Rgba {
    layer_rgba(layer, LAYER_ALPHA)
}

pub fn layer_highlight_color(layer: i16) -> Rgba {
    layer_rgba(layer, LAYER_HIGHLIGHT_ALPHA)
}

pub fn layer_outline_color(layer: i16) -> Rgba {
    layer_rgba(layer, 0xff)
}

fn layer_rgba(layer: i16, alpha: u32) -> Rgba {
    let color = layers::color(layer).unwrap_or_else(|| {
        let index = layer.rem_euclid(FALLBACK_LAYER_COLORS.len() as i16) as usize;
        FALLBACK_LAYER_COLORS[index]
    });
    rgba((color << 8) | alpha)
}

pub fn violation_color() -> Rgba {
    rgba((VIOLATION << 8) | VIOLATION_ALPHA)
}

pub fn violation_outline_color() -> Rgba {
    rgba((VIOLATION << 8) | 0xff)
}

pub fn hover_color() -> Rgba {
    rgba((HOVER << 8) | HOVER_ALPHA)
}
