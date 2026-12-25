use gds::Element;
use gpui_kit::{App, Global};

#[derive(Default)]
struct Clipboard {
    elements: Vec<Element>,
    db_unit: f64,
}

impl Global for Clipboard {}

pub fn copy(elements: Vec<Element>, db_unit: f64, cx: &mut App) {
    cx.set_global(Clipboard { elements, db_unit });
}

pub fn contents(db_unit: f64, cx: &App) -> Vec<Element> {
    cx.try_global::<Clipboard>()
        .map_or_else(Vec::new, |clipboard| clipboard.in_units_of(db_unit))
}

impl Clipboard {
    fn in_units_of(&self, db_unit: f64) -> Vec<Element> {
        let mut elements = self.elements.clone();
        if self.db_unit != db_unit {
            for element in &mut elements {
                element.scale(self.db_unit / db_unit);
            }
        }
        elements
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gds::{Boundary, Point};

    #[test]
    fn shapes_keep_their_real_size_in_a_layout_with_other_units() {
        let square = |side: i32| {
            Element::from(
                Boundary::rectangle(11, Point::new(0, 0), Point::new(side, side)).unwrap(),
            )
        };
        let clipboard = Clipboard {
            elements: vec![square(650)],
            db_unit: 1e-10,
        };
        assert_eq!(clipboard.in_units_of(1e-10), vec![square(650)]);
        assert_eq!(clipboard.in_units_of(1e-9), vec![square(65)]);
    }
}
