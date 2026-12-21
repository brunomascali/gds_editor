use gpui_kit::{Rgba, rgba};

pub const BACKGROUND: u32 = 0x1e1f22;
pub const TOOLBAR: u32 = 0x2b2d30;
pub const BOTTOMBAR: u32 = 0x2b2d30;
pub const RIGHTMENU: u32 = 0x2b2d30;
pub const SELECTION: u32 = 0xdfe1e5;
pub const HOVER: u32 = 0xdfe1e5;
const HOVER_ALPHA: u32 = 0x99;
pub const GRID: u32 = 0x3c3f44;

pub const LAYER_COLORS: [u32; 12] = [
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

pub fn layer_color(layer: i16) -> Rgba {
    let index = layer.rem_euclid(LAYER_COLORS.len() as i16) as usize;
    rgba((LAYER_COLORS[index] << 8) | LAYER_ALPHA)
}

pub fn hover_color() -> Rgba {
    rgba((HOVER << 8) | HOVER_ALPHA)
}
