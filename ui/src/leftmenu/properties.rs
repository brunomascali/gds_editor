use gds::Boundary;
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

        let Some(boundary) = cell_view.selected_boundary(cx) else {
            let message = match cell_view.selected_count() {
                0 => "No polygon selected".to_string(),
                count => format!("{count} polygons selected"),
            };
            return content.text_color(muted).child(message);
        };

        content.children(
            boundary_properties(boundary, cell_view.db_unit(cx))
                .into_iter()
                .map(|(label, value)| {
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
                }),
        )
    }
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
    use gds::Point;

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
