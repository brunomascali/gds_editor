use std::{collections::HashSet, sync::Arc};

use gds::Cell;
use gpui_kit::{Bounds, Corners, Pixels, Point, RenderImage, Rgba, Window, fill, px, rgb, size};
use tiny_skia_path::{
    Path, PathBuilder, PathSegment, Point as Vertex, Stroke, StrokeDash, Transform,
};

use crate::{
    rendering::{
        coverage::{Coverage, Side},
        gpu, grid,
        painter::{self, Overlay, Pen, Surface},
        viewport::Viewport,
    },
    theme::colors,
};

const BYTES_PER_PIXEL: usize = 4;
const STROKE_RESOLUTION: f32 = 1.;

#[derive(PartialEq)]
struct View {
    bounds: Bounds<Pixels>,
    scale_factor: f32,
    viewport: Viewport,
    hidden_layers: HashSet<i16>,
    highlighted_layers: HashSet<i16>,
    lifted: HashSet<usize>,
}

struct Drawing {
    cell: Arc<Cell>,
    view: View,
    image: Arc<RenderImage>,
}

#[derive(Default)]
pub struct LayoutImage {
    drawing: Option<Drawing>,
}

impl LayoutImage {
    pub fn paint(
        &mut self,
        window: &mut Window,
        bounds: Bounds<Pixels>,
        viewport: &Viewport,
        cell: &Arc<Cell>,
        overlay: &Overlay,
        snap_step: i64,
    ) {
        let dots = || grid::dots(bounds, viewport, overlay.user_unit, snap_step);
        if gpu::is_available(window) {
            for dot in dots() {
                window.paint_quad(fill(dot, rgb(colors::GRID)));
            }
            painter::paint_shapes(window, bounds, viewport, &cell.elements, overlay);
            return;
        }
        let view = View {
            bounds,
            scale_factor: window.scale_factor(),
            viewport: *viewport,
            hidden_layers: overlay.hidden_layers.clone(),
            highlighted_layers: overlay.highlighted_layers.clone(),
            lifted: overlay.lifted.clone(),
        };
        let is_current =
            |drawing: &Drawing| Arc::ptr_eq(&drawing.cell, cell) && drawing.view == view;
        if !self.drawing.as_ref().is_some_and(is_current) {
            let Some(mut raster) = Raster::new(bounds, view.scale_factor) else {
                return;
            };
            raster.paint_grid(&dots());
            painter::paint_shapes(&mut raster, bounds, viewport, &cell.elements, overlay);
            let drawing = Drawing {
                cell: cell.clone(),
                view,
                image: Arc::new(raster.into_image()),
            };
            if let Some(old) = self.drawing.replace(drawing) {
                let _ = window.drop_image(old.image);
            }
        }
        let Some(drawing) = &self.drawing else {
            return;
        };
        let pixels = drawing.image.size(0);
        let area = Bounds {
            origin: bounds.origin,
            size: size(
                px(pixels.width.0 as f32 / drawing.view.scale_factor),
                px(pixels.height.0 as f32 / drawing.view.scale_factor),
            ),
        };
        let image = drawing.image.clone();
        if let Err(error) = window.paint_image(area, area, Corners::default(), image, 0, false) {
            eprintln!("Error painting the layout: {error}");
        }
    }
}

struct Raster {
    width: u32,
    height: u32,
    transform: Transform,
    fills: Vec<(Vec<Side>, Rgba)>,
}

impl Raster {
    fn new(bounds: Bounds<Pixels>, scale_factor: f32) -> Option<Self> {
        let pixels = |length: Pixels| (length.as_f32() * scale_factor).round() as u32;
        let (width, height) = (pixels(bounds.size.width), pixels(bounds.size.height));
        (width > 0 && height > 0).then(|| Self {
            width,
            height,
            transform: Transform::from_translate(
                -bounds.origin.x.as_f32(),
                -bounds.origin.y.as_f32(),
            )
            .post_scale(scale_factor, scale_factor),
            fills: vec![],
        })
    }

    fn paint_grid(&mut self, dots: &[Bounds<Pixels>]) {
        let mut path = PathBuilder::default();
        for dot in dots {
            painter::trace(
                &mut path,
                painter::rectangle(dot.origin, dot.bottom_right()),
            );
        }
        self.fill(path, rgb(colors::GRID));
    }

    fn add(&mut self, path: Path, color: Rgba) {
        if let Some(path) = path.transform(self.transform) {
            self.fills.push((sides(&path), color));
        }
    }

    fn into_image(self) -> RenderImage {
        let row_bytes = self.width as usize * BYTES_PER_PIXEL;
        let mut pixels = vec![0; row_bytes * self.height as usize];
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let rows = (self.height as usize).div_ceil(threads);

        std::thread::scope(|scope| {
            for (i, band) in pixels.chunks_mut(rows * row_bytes).enumerate() {
                let raster = &self;
                scope.spawn(move || raster.paint_band(band, i * rows));
            }
        });

        let buffer = image::RgbaImage::from_raw(self.width, self.height, pixels);
        RenderImage::new([image::Frame::new(buffer.unwrap_or_default())])
    }

    fn paint_band(&self, band: &mut [u8], first_row: usize) {
        let width = self.width as usize;
        let background = opaque(rgb(colors::BACKGROUND));
        band.as_chunks_mut::<BYTES_PER_PIXEL>().0.fill(background);

        let mut coverage = Coverage::new(width, band.len() / (width * BYTES_PER_PIXEL));
        for (sides, color) in &self.fills {
            for side in sides {
                coverage.add(side, first_row as f32);
            }
            let channels = [color.b, color.g, color.r].map(|channel| channel * 255.);
            let pixels = band.as_chunks_mut::<BYTES_PER_PIXEL>().0;
            coverage.drain(|row, x, amount| {
                let alpha = amount * color.a;
                let pixel = &mut pixels[row * width + x];
                for (value, channel) in pixel.iter_mut().zip(channels) {
                    let old = *value as f32;
                    *value = (old + (channel - old) * alpha + 0.5) as u8;
                }
            });
        }
    }
}

fn opaque(color: Rgba) -> [u8; BYTES_PER_PIXEL] {
    [color.b, color.g, color.r, 1.].map(|channel| (channel * 255.).round() as u8)
}

fn sides(path: &Path) -> Vec<Side> {
    let corner = |point: Vertex| (point.x, point.y);
    let (mut start, mut last) = ((0., 0.), (0., 0.));
    let mut sides = Vec::with_capacity(path.len());
    for segment in path.segments() {
        let to = match segment {
            PathSegment::MoveTo(point) => {
                start = corner(point);
                last = start;
                continue;
            }
            PathSegment::LineTo(point)
            | PathSegment::QuadTo(_, point)
            | PathSegment::CubicTo(_, _, point) => corner(point),
            PathSegment::Close => start,
        };
        if last.1 != to.1 {
            sides.push(Side { from: last, to });
        }
        last = to;
    }
    sides
}

impl Pen for PathBuilder {
    fn move_to(&mut self, to: Point<Pixels>) {
        PathBuilder::move_to(self, to.x.as_f32(), to.y.as_f32());
    }

    fn line_to(&mut self, to: Point<Pixels>) {
        PathBuilder::line_to(self, to.x.as_f32(), to.y.as_f32());
    }

    fn close(&mut self) {
        PathBuilder::close(self);
    }
}

impl Surface for Raster {
    type Path = PathBuilder;

    fn fill(&mut self, path: PathBuilder, color: Rgba) {
        if let Some(path) = path.finish() {
            self.add(path, color);
        }
    }

    fn stroke(&mut self, path: PathBuilder, width: f32, dash: Option<[f32; 2]>, color: Rgba) {
        let dash = dash.and_then(|dash| StrokeDash::new(dash.to_vec(), 0.));
        let path = path.finish().and_then(|path| match &dash {
            Some(dash) => path.dash(dash, STROKE_RESOLUTION),
            None => Some(path),
        });
        let stroke = Stroke {
            width,
            ..Default::default()
        };
        if let Some(path) = path.and_then(|path| path.stroke(&stroke, STROKE_RESOLUTION)) {
            self.add(path, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gds::{Boundary, Element, Rect};
    use gpui_kit::point;

    fn image_of(elements: &[Element], hidden: &[i16]) -> RenderImage {
        let bounds = Bounds {
            origin: point(px(100.), px(50.)),
            size: size(px(40.), px(20.)),
        };
        let extents = Rect {
            min: gds::Point::new(0, 0),
            max: gds::Point::new(40, 20),
        };
        let viewport = Viewport::fit(bounds, &extents, 1.).unwrap();
        let overlay = Overlay {
            hidden_layers: hidden.iter().copied().collect(),
            ..Default::default()
        };
        let mut raster = Raster::new(bounds, 2.).unwrap();
        painter::paint_shapes(&mut raster, bounds, &viewport, elements, &overlay);
        raster.into_image()
    }

    fn pixel(image: &RenderImage, x: usize, y: usize) -> [u8; 3] {
        let bytes = image.as_bytes(0).unwrap();
        let start = (y * image.size(0).width.0 as usize + x) * 4;
        [bytes[start], bytes[start + 1], bytes[start + 2]]
    }

    fn rectangle(x0: i32, y0: i32, x1: i32, y1: i32) -> Element {
        let corner = |x, y| gds::Point::new(x, y);
        Element::Boundary(Boundary::rectangle(11, corner(x0, y0), corner(x1, y1)).unwrap())
    }

    #[test]
    fn shapes_are_drawn_where_they_are() {
        let image = image_of(&[rectangle(10, 5, 30, 15)], &[]);
        let background = rgb(colors::BACKGROUND);
        let background =
            [background.b, background.g, background.r].map(|c| (c * 255.).round() as u8);
        assert_eq!(image.size(0).width.0, 80);
        assert_eq!(image.size(0).height.0, 40);
        assert_eq!(pixel(&image, 5, 5), background);
        assert_eq!(pixel(&image, 70, 20), background);
        let inside = pixel(&image, 40, 20);
        assert!(inside[0] > inside[2], "metal1 should be blue: {inside:?}");

        let hidden = image_of(&[rectangle(10, 5, 30, 15)], &[11]);
        assert_eq!(pixel(&hidden, 40, 20), background);
    }

    #[test]
    fn overlapping_shapes_of_one_layer_look_like_one_shape() {
        let one = image_of(&[rectangle(10, 5, 30, 15)], &[]);
        let two = image_of(&[rectangle(2, 5, 25, 15), rectangle(15, 5, 38, 15)], &[]);
        assert_eq!(pixel(&one, 40, 20), pixel(&two, 40, 20));
    }
}
