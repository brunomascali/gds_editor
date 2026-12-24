use gds::{Boundary, Cell, Element, Point};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::ActiveTheme,
    div, px, rgb,
};

use crate::{
    cell_view::CellView,
    colors, layers,
    units::{format_area, format_length},
};

pub struct Properties {
    cell_view: Entity<CellView>,
}

impl Properties {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self { cell_view }
    }
}

impl Render for Properties {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let muted = cx.theme().muted_foreground;
        let content = div()
            .w_full()
            .px_4()
            .flex()
            .flex_col()
            .gap_2()
            .text_size(px(13.));

        let db_unit = cell_view.db_unit(cx);
        let properties = match (cell_view.selected_boundary(cx), cell_view.selected_count()) {
            (Some(boundary), _) => boundary_properties(boundary, db_unit).to_vec(),
            (None, 0) => {
                cell_properties(cell_view.get_cell(cx), cell_view.expanded_cell(), db_unit)
            }
            (None, count) => {
                return content
                    .text_color(muted)
                    .child(format!("{count} polygons selected"));
            }
        };

        content.children(properties.into_iter().map(|(label, value)| {
            div()
                .flex()
                .justify_between()
                .gap_2()
                .child(div().flex_shrink_0().text_color(muted).child(label))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(colors::SELECTION))
                        .child(value),
                )
        }))
    }
}

fn cell_properties(cell: &Cell, expanded: &Cell, db_unit: f64) -> Vec<(&'static str, String)> {
    let count = |matches: fn(&Element) -> bool| {
        let count = cell.elements.iter().filter(|e| matches(e)).count();
        count.to_string()
    };
    let mut properties = vec![];
    if let Some((width, height)) = cell_size(expanded) {
        properties.push(("Width", format_length(width, db_unit)));
        properties.push(("Height", format_length(height, db_unit)));
    }
    properties.push(("Polygons", count(|e| matches!(e, Element::Boundary(_)))));
    let cells: usize = cell
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::SRef(sref) => Some(sref.positions().len()),
            _ => None,
        })
        .sum();
    if cells > 0 {
        properties.push(("Cells", cells.to_string()));
    }
    let paths = count(|e| matches!(e, Element::Path(_)));
    if paths != "0" {
        properties.push(("Paths", paths));
    }
    properties.push(("Labels", count(|e| matches!(e, Element::Text(_)))));
    properties.push(("Layers", expanded.layers().len().to_string()));
    properties
}

fn cell_size(cell: &Cell) -> Option<(f64, f64)> {
    let points = || {
        cell.elements.iter().flat_map(|element| match element {
            Element::Boundary(boundary) => boundary.coordinates.as_slice(),
            Element::Path(path) => path.coordinates.as_slice(),
            _ => &[],
        })
    };
    let span = |axis: fn(&Point) -> i32| {
        let min = points().map(axis).min()?;
        let max = points().map(axis).max()?;
        Some(max as f64 - min as f64)
    };
    Some((span(|p| p.x)?, span(|p| p.y)?))
}

fn boundary_properties(boundary: &Boundary, db_unit: f64) -> [(&'static str, String); 5] {
    let origin = boundary.lower_left().unwrap_or_default();
    [
        ("Layer", layers::name(boundary.layer)),
        ("X", format_length(origin.x as f64, db_unit)),
        ("Y", format_length(origin.y as f64, db_unit)),
        ("Area", format_area(boundary.area(), db_unit)),
        ("Perimeter", format_length(boundary.perimeter(), db_unit)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_of_a_cell() {
        let polygon = |layer, (x0, y0), (x1, y1)| {
            Element::Boundary(Boundary {
                layer,
                coordinates: vec![Point::new(x0, y0), Point::new(x1, y0), Point::new(x1, y1)],
                ..Default::default()
            })
        };
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![
                polygon(9, (1000, 500), (2000, 1500)),
                polygon(11, (1500, 500), (4000, 1000)),
                Element::Text(gds::Text::default()),
            ],
        };
        assert_eq!(
            cell_properties(&cell, &cell, 1e-10),
            [
                ("Width", "0.3000 µm".to_string()),
                ("Height", "0.1000 µm".to_string()),
                ("Polygons", "2".to_string()),
                ("Labels", "1".to_string()),
                ("Layers", "3".to_string()),
            ]
        );
    }

    #[test]
    fn a_chip_counts_its_cells_and_measures_what_is_inside_them() {
        let chip = Cell {
            name: "CHIP".into(),
            elements: vec![
                Element::SRef(gds::SRef::default()),
                Element::SRef(gds::SRef::default()),
            ],
        };
        let expanded = Cell {
            name: "CHIP".into(),
            elements: vec![Element::Boundary(Boundary {
                layer: 9,
                coordinates: vec![Point::new(0, 0), Point::new(1000, 0), Point::new(1000, 500)],
                ..Default::default()
            })],
        };
        assert_eq!(
            cell_properties(&chip, &expanded, 1e-10),
            [
                ("Width", "0.1000 µm".to_string()),
                ("Height", "0.0500 µm".to_string()),
                ("Polygons", "0".to_string()),
                ("Cells", "2".to_string()),
                ("Labels", "0".to_string()),
                ("Layers", "1".to_string()),
            ]
        );
    }

    #[test]
    fn an_empty_cell_has_no_size() {
        assert_eq!(cell_size(&Cell::default()), None);
    }

    #[test]
    fn properties_of_a_contact() {
        let boundary = Boundary {
            layer: 10,
            coordinates: vec![
                Point::new(100, -250),
                Point::new(750, -250),
                Point::new(750, 400),
                Point::new(100, 400),
            ],
            ..Default::default()
        };
        assert_eq!(
            boundary_properties(&boundary, 1e-10).map(|(_, value)| value),
            [
                layers::name(10).as_str(),
                "0.0100 µm",
                "-0.0250 µm",
                "0.004225 µm²",
                "0.2600 µm"
            ]
        );
    }
}
