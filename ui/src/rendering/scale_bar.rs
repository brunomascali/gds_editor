use gpui_kit::{App, Bounds, Pixels, Window, fill, point, px, rgb, size};

use crate::{
    rendering::{
        labels::{self, Label},
        viewport::Viewport,
    },
    theme::colors,
    units::MICRONS_PER_METER,
};

const MAX_WIDTH_PX: f32 = 140.;
const MAX_SHARE: f32 = 0.25;
const MARGIN_PX: f32 = 20.;
const LINE_WIDTH_PX: f32 = 2.;
const TICK_HEIGHT_PX: f32 = 8.;
const LABEL_GAP_PX: f32 = 7.;
const HEIGHT_PX: f32 = 18.;
const BACKING_MARGIN_PX: f32 = 6.;
const BACKING_RADIUS_PX: f32 = 4.;

pub fn paint(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    vp: &Viewport,
    db_unit: f64,
) {
    let longest = MAX_WIDTH_PX.min(bounds.size.width.as_f32() * MAX_SHARE);
    let pixels_per_micron = f64::from(vp.scale) / (db_unit * MICRONS_PER_METER);
    let Some((width, text)) = length(pixels_per_micron, longest) else {
        return;
    };
    let line = px(LINE_WIDTH_PX);
    let tick = px(TICK_HEIGHT_PX);
    let end = bounds.bottom_right() - point(px(MARGIN_PX), px(MARGIN_PX));
    let start = point(end.x - px(width), end.y);
    let bars = [
        Bounds::new(point(start.x, start.y - line), size(px(width), line)),
        Bounds::new(point(start.x, start.y - tick), size(line, tick)),
        Bounds::new(point(end.x - line, end.y - tick), size(line, tick)),
    ];
    let backing = Bounds::from_corners(start - point(px(0.), px(HEIGHT_PX)), end);
    window.paint_quad(
        fill(
            backing.dilate(px(BACKING_MARGIN_PX)),
            colors::label_backing_color(),
        )
        .corner_radii(px(BACKING_RADIUS_PX)),
    );
    for bar in bars {
        window.paint_quad(fill(bar, rgb(colors::SELECTION)));
    }
    let label = Label {
        position: point(start.x + px(width / 2.), start.y - px(LABEL_GAP_PX)),
        anchor: (0.5, 1.),
        text,
        color: rgb(colors::SELECTION).into(),
        has_backing: false,
    };
    labels::paint_label(window, cx, bounds, label);
}

fn length(pixels_per_micron: f64, longest_px: f32) -> Option<(f32, String)> {
    let longest = f64::from(longest_px) / pixels_per_micron;
    if !longest.is_finite() || longest <= 0. {
        return None;
    }
    let exponent = longest.log10().floor() as i32;
    let decade = 10f64.powi(exponent);
    let multiple = [5., 2., 1.]
        .into_iter()
        .find(|multiple| multiple * decade <= longest)?;
    let microns = multiple * decade;
    let text = if microns < 0.099 {
        let decimals = (-exponent - 3).max(0) as usize;
        format!("{:.decimals$} nm", microns * 1000.)
    } else {
        let decimals = (-exponent).max(0) as usize;
        format!("{microns:.decimals$} µm")
    };
    Some(((microns * pixels_per_micron) as f32, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_the_longest_round_length_that_fits() {
        let text = |pixels_per_micron| length(pixels_per_micron, 140.).unwrap().1;
        assert_eq!(text(1.), "100 µm");
        assert_eq!(text(60.), "2 µm");
        assert_eq!(text(350.), "0.2 µm");
        assert_eq!(text(2000.), "50 nm");
        assert_eq!(text(200_000.), "0.5 nm");
    }

    #[test]
    fn the_bar_is_as_wide_as_its_length_on_screen() {
        let (width, _) = length(350., 140.).unwrap();
        assert_eq!(width.round(), 70.);
        assert_eq!(length(0., 140.), None);
    }
}
