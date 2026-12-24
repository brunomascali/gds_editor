use std::collections::BTreeMap;

use crate::{BooleanOperation, Boundary, Cell, Element, Point, Rect, combine};

#[derive(Debug, Clone, PartialEq)]
pub struct Replacement {
    pub indices: Vec<usize>,
    pub elements: Vec<Element>,
    pub added: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Clockwise,
    LeftToRight,
    TopToBottom,
}

impl Turn {
    fn around(self, points: &[Point], step: i32) -> Option<impl Fn(Point) -> Option<Point>> {
        let Rect { min, max } = Rect::around(points.iter().copied())?;
        let on_grid = points.iter().all(|p| p.x % step == 0 && p.y % step == 0);
        let step = i64::from(if on_grid { step } else { 1 });
        let (x, y) = (
            i64::from(min.x) + i64::from(max.x),
            i64::from(min.y) + i64::from(max.y),
        );
        let is_wide = i64::from(max.x) - i64::from(min.x) > i64::from(max.y) - i64::from(min.y);
        let half = |twice: i64| {
            if is_wide {
                twice.div_euclid(2 * step) * step
            } else {
                -(-twice).div_euclid(2 * step) * step
            }
        };
        let offset = match self {
            Self::Clockwise => (half(x - y), half(x + y)),
            Self::LeftToRight => (x, 0),
            Self::TopToBottom => (0, y),
        };
        Some(move |p: Point| {
            let (x, y) = (i64::from(p.x), i64::from(p.y));
            let (x, y) = match self {
                Self::Clockwise => (y, -x),
                Self::LeftToRight => (-x, y),
                Self::TopToBottom => (x, -y),
            };
            Some(Point::new(
                (x + offset.0).try_into().ok()?,
                (y + offset.1).try_into().ok()?,
            ))
        })
    }
}

impl Cell {
    pub fn turn(
        &mut self,
        indices: impl IntoIterator<Item = usize>,
        turn: Turn,
        step: i32,
    ) -> Option<Replacement> {
        let (indices, mut boundaries) = self.boundaries_of(indices);
        let points: Vec<Point> = boundaries
            .iter()
            .flat_map(|boundary| boundary.coordinates.iter().copied())
            .collect();
        let turned = turn.around(&points, step)?;
        for boundary in &mut boundaries {
            for point in &mut boundary.coordinates {
                *point = turned(*point)?;
            }
        }
        Some(self.replace(indices, boundaries))
    }

    pub fn change_layer(
        &mut self,
        indices: impl IntoIterator<Item = usize>,
        layer: i16,
    ) -> Option<Replacement> {
        let (indices, boundaries): (Vec<usize>, Vec<Boundary>) = {
            let (indices, boundaries) = self.boundaries_of(indices);
            indices
                .into_iter()
                .zip(boundaries)
                .filter(|(_, boundary)| boundary.layer != layer)
                .map(|(index, boundary)| (index, Boundary { layer, ..boundary }))
                .unzip()
        };
        (!indices.is_empty()).then(|| self.replace(indices, boundaries))
    }

    fn boundaries_of(
        &self,
        indices: impl IntoIterator<Item = usize>,
    ) -> (Vec<usize>, Vec<Boundary>) {
        let mut indices: Vec<usize> = indices.into_iter().collect();
        indices.sort_unstable();
        indices
            .into_iter()
            .filter_map(|index| match self.elements.get(index)? {
                Element::Boundary(boundary) => Some((index, boundary.clone())),
                _ => None,
            })
            .unzip()
    }

    pub fn add_boundary(&mut self, boundary: Boundary) -> Replacement {
        self.replace(vec![], vec![boundary])
    }

    pub fn merge_boundary(&mut self, boundary: Boundary) -> Option<Replacement> {
        let touching: Vec<(usize, &Boundary)> = self
            .boundaries_on(boundary.layer)
            .filter(|(_, other)| is_joined(other, &boundary))
            .collect();
        let Some(&(_, first)) = touching.first() else {
            return Some(self.add_boundary(boundary));
        };
        let already_covered = touching.iter().any(|(_, other)| {
            combine([&boundary], [*other], BooleanOperation::Not, boundary.layer).is_empty()
        });
        if touching.len() == 1 && already_covered {
            return None;
        }

        let merged = combined(
            touching.iter().map(|&(_, other)| other),
            &boundary,
            BooleanOperation::Or,
            first,
        );
        let indices = touching.iter().map(|&(i, _)| i).collect();
        Some(self.replace(indices, merged))
    }

    pub fn can_merge(&self, indices: impl IntoIterator<Item = usize>) -> bool {
        joined_pairs(&self.shapes(indices)).next().is_some()
    }

    pub fn merge_boundaries(
        &mut self,
        indices: impl IntoIterator<Item = usize>,
    ) -> Option<Replacement> {
        let shapes = self.shapes(indices);
        let mut group: Vec<usize> = (0..shapes.len()).collect();
        for (a, b) in joined_pairs(&shapes) {
            let (kept, absorbed) = (group[a].min(group[b]), group[a].max(group[b]));
            if kept != absorbed {
                for member in &mut group {
                    if *member == absorbed {
                        *member = kept;
                    }
                }
            }
        }

        let mut groups: BTreeMap<usize, Vec<&Shape>> = BTreeMap::new();
        for (shape, group) in shapes.iter().zip(group) {
            groups.entry(group).or_default().push(shape);
        }
        groups.retain(|_, members| members.len() > 1);
        if groups.is_empty() {
            return None;
        }

        let (indices, merged): (Vec<Vec<usize>>, Vec<Vec<Boundary>>) = groups
            .into_values()
            .filter_map(|members| {
                let first = members.iter().min_by_key(|shape| shape.index)?.boundary;
                let all = members.iter().map(|shape| shape.boundary);
                Some((
                    members.iter().map(|shape| shape.index).collect(),
                    combined(all, first, BooleanOperation::Or, first),
                ))
            })
            .unzip();
        Some(self.replace(indices.concat(), merged.concat()))
    }

    fn shapes(&self, indices: impl IntoIterator<Item = usize>) -> Vec<Shape<'_>> {
        let mut shapes: Vec<Shape> = indices
            .into_iter()
            .filter_map(|index| match self.elements.get(index)? {
                Element::Boundary(boundary) => Some(Shape {
                    index,
                    boundary,
                    bounds: Rect::around(boundary.coordinates.iter().copied())?,
                }),
                _ => None,
            })
            .collect();
        shapes.sort_unstable_by_key(|shape| (shape.boundary.layer, shape.bounds.min.x));
        shapes
    }

    pub fn erase_boundary(&mut self, area: &Boundary) -> Option<Replacement> {
        let (indices, remains): (Vec<usize>, Vec<Vec<Boundary>>) = self
            .boundaries_on(area.layer)
            .filter(|(_, other)| {
                !combine([*other], [area], BooleanOperation::And, area.layer).is_empty()
            })
            .map(|(i, other)| (i, combined([other], area, BooleanOperation::Not, other)))
            .unzip();
        if indices.is_empty() {
            return None;
        }
        Some(self.replace(indices, remains.concat()))
    }

    pub fn restore(&mut self, replacement: Replacement) {
        let kept = self.elements.len().saturating_sub(replacement.added);
        self.elements.truncate(kept);
        self.add_elements(replacement.indices, replacement.elements);
    }

    pub fn replace(&mut self, mut indices: Vec<usize>, boundaries: Vec<Boundary>) -> Replacement {
        indices.sort_unstable_by(|a, b| b.cmp(a));
        let elements = self.remove_elements(indices.iter().copied());
        let added = boundaries.len();
        self.elements
            .extend(boundaries.into_iter().map(Element::Boundary));
        Replacement {
            indices,
            elements,
            added,
        }
    }
}

struct Shape<'a> {
    index: usize,
    boundary: &'a Boundary,
    bounds: Rect,
}

fn joined_pairs(shapes: &[Shape]) -> impl Iterator<Item = (usize, usize)> {
    shapes.iter().enumerate().flat_map(move |(i, a)| {
        shapes[i + 1..]
            .iter()
            .enumerate()
            .take_while(|(_, b)| {
                a.boundary.layer == b.boundary.layer && b.bounds.min.x <= a.bounds.max.x
            })
            .filter(|(_, b)| {
                a.bounds.min.y <= b.bounds.max.y
                    && b.bounds.min.y <= a.bounds.max.y
                    && is_joined(a.boundary, b.boundary)
            })
            .map(move |(offset, _)| (i, i + 1 + offset))
    })
}

fn is_joined(first: &Boundary, second: &Boundary) -> bool {
    let pieces = |second: Option<&Boundary>| {
        combine([first], second, BooleanOperation::Or, first.layer).len()
    };
    pieces(Some(second)) <= pieces(None)
}

pub(crate) fn combined<'a>(
    boundaries: impl IntoIterator<Item = &'a Boundary>,
    other: &'a Boundary,
    operation: BooleanOperation,
    like: &Boundary,
) -> Vec<Boundary> {
    combine(boundaries, [other], operation, like.layer)
        .into_iter()
        .map(|mut boundary| {
            boundary.datatype = like.datatype;
            if let Some(&first) = boundary.coordinates.first()
                && boundary.coordinates.last() != Some(&first)
            {
                boundary.coordinates.push(first);
            }
            boundary
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYER: i16 = 11;

    fn rect(layer: i16, x0: i32, y0: i32, x1: i32, y1: i32) -> Boundary {
        Boundary::rectangle(layer, Point::new(x0, y0), Point::new(x1, y1)).unwrap()
    }

    fn cell(boundaries: impl IntoIterator<Item = Boundary>) -> Cell {
        Cell {
            name: "TOP".into(),
            elements: boundaries.into_iter().map(Element::Boundary).collect(),
        }
    }

    fn areas(cell: &Cell, layer: i16) -> Vec<i64> {
        let mut areas: Vec<_> = cell
            .boundaries_on(layer)
            .map(|(_, boundary)| boundary.area())
            .collect();
        areas.sort_unstable();
        areas
    }

    fn assert_restores(before: &Cell, mut after: Cell, replacement: Replacement) {
        after.restore(replacement);
        assert_eq!(&after, before);
    }

    #[test]
    fn adding_keeps_overlapping_polygons_apart() {
        let before = cell([rect(LAYER, 0, 0, 10, 10)]);
        let mut after = before.clone();
        let replacement = after.add_boundary(rect(LAYER, 5, 0, 15, 10));
        assert_eq!(areas(&after, LAYER), [100, 100]);
        assert_restores(&before, after, replacement);
    }

    #[test]
    fn merging_joins_only_touching_polygons_of_the_layer() {
        let before = cell([
            rect(LAYER, 0, 0, 10, 10),
            rect(12, 0, 0, 10, 10),
            rect(LAYER, 100, 0, 110, 10),
            rect(LAYER, 20, 0, 30, 10),
        ]);
        let mut after = before.clone();
        let replacement = after
            .merge_boundary(rect(LAYER, 5, 0, 20, 10))
            .expect("the layer changes");
        assert_eq!(areas(&after, LAYER), [100, 300]);
        assert_eq!(areas(&after, 12), [100]);
        assert_restores(&before, after, replacement);
    }

    #[test]
    fn merging_away_from_everything_adds_the_polygon() {
        let mut cell = cell([rect(LAYER, 0, 0, 10, 10)]);
        let far = rect(LAYER, 50, 50, 60, 60);
        let replacement = cell.merge_boundary(far.clone()).unwrap();
        assert!(replacement.indices.is_empty());
        assert_eq!(cell.elements.last(), Some(&Element::Boundary(far)));
    }

    #[test]
    fn merging_inside_a_polygon_changes_nothing() {
        let before = cell([rect(LAYER, 0, 0, 10, 10)]);
        let mut after = before.clone();
        assert_eq!(after.merge_boundary(rect(LAYER, 2, 2, 8, 8)), None);
        assert_eq!(after, before);
    }

    #[test]
    fn merging_a_selection_joins_what_touches_on_each_layer() {
        let before = cell([
            rect(LAYER, 20, 0, 30, 10),
            rect(12, 0, 0, 10, 10),
            rect(LAYER, 0, 0, 10, 10),
            rect(12, 10, 0, 20, 10),
            rect(LAYER, 10, 0, 20, 10),
            rect(LAYER, 100, 0, 110, 10),
            rect(LAYER, 30, 0, 40, 10),
        ]);
        let mut after = before.clone();
        let selection = 0..6;
        assert!(before.can_merge(selection.clone()));
        let replacement = after.merge_boundaries(selection).unwrap();
        assert_eq!(replacement.added, 2);
        assert_eq!(areas(&after, LAYER), [100, 100, 300]);
        assert_eq!(areas(&after, 12), [200]);
        assert_restores(&before, after, replacement);
    }

    #[test]
    fn merging_a_selection_that_does_not_touch_changes_nothing() {
        let before = cell([
            rect(LAYER, 0, 0, 10, 10),
            rect(LAYER, 11, 0, 20, 10),
            rect(LAYER, 0, 11, 10, 20),
            rect(12, 0, 0, 10, 10),
        ]);
        let mut after = before.clone();
        assert!(!before.can_merge(0..4));
        assert!(!before.can_merge([0]));
        assert_eq!(after.merge_boundaries(0..4), None);
        assert_eq!(after, before);
    }

    fn turned(cell: &Cell, turns: &[Turn], step: i32) -> Vec<Rect> {
        let mut cell = cell.clone();
        for &turn in turns {
            cell.turn(0..cell.elements.len(), turn, step).unwrap();
        }
        (0..cell.elements.len())
            .map(|i| cell.shapes([i]).remove(0).bounds)
            .collect()
    }

    fn bounds(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect {
            min: Point::new(x0, y0),
            max: Point::new(x1, y1),
        }
    }

    #[test]
    fn mirroring_swaps_the_sides_of_the_selection() {
        let cell = cell([rect(LAYER, 0, 0, 10, 10), rect(12, 10, 0, 40, 20)]);
        assert_eq!(
            turned(&cell, &[Turn::LeftToRight], 5),
            [bounds(30, 0, 40, 10), bounds(0, 0, 30, 20)]
        );
        assert_eq!(
            turned(&cell, &[Turn::TopToBottom], 5),
            [bounds(0, 10, 10, 20), bounds(10, 0, 40, 20)]
        );
    }

    #[test]
    fn rotating_turns_clockwise_around_the_middle() {
        let cell = cell([rect(LAYER, 0, 0, 10, 10), rect(12, 10, 0, 40, 20)]);
        assert_eq!(
            turned(&cell, &[Turn::Clockwise], 5),
            [bounds(10, 20, 20, 30), bounds(10, -10, 30, 20)]
        );
    }

    #[test]
    fn rotating_stays_on_the_grid_and_comes_back_after_four_turns() {
        for (width, height) in [(125, 50), (50, 125), (75, 75), (100, 50), (111, 40)] {
            let cell = cell([rect(LAYER, -25, 50, width - 25, height + 50)]);
            let once = turned(&cell, &[Turn::Clockwise], 25);
            if width % 25 == 0 {
                assert_eq!((once[0].min.x % 25, once[0].min.y % 25), (0, 0));
            }
            assert_eq!(
                turned(&cell, &[Turn::Clockwise; 4], 25),
                turned(&cell, &[], 25)
            );
        }
    }

    #[test]
    fn turning_can_be_undone_and_needs_a_polygon() {
        let before = cell([rect(LAYER, 0, 0, 10, 10), rect(12, 10, 0, 40, 20)]);
        let mut after = before.clone();
        let replacement = after.turn([1], Turn::Clockwise, 5).unwrap();
        assert_eq!(areas(&after, LAYER), [100]);
        assert_restores(&before, after, replacement);
        assert_eq!(before.clone().turn([], Turn::Clockwise, 5), None);
    }

    #[test]
    fn changing_the_layer_leaves_shapes_already_there_alone() {
        let before = cell([rect(LAYER, 0, 0, 10, 10), rect(12, 10, 0, 40, 20)]);
        let mut after = before.clone();
        let replacement = after.change_layer(0..2, 12).unwrap();
        assert_eq!(replacement.indices, [0]);
        assert_eq!(areas(&after, 12), [100, 600]);
        assert_eq!(after.change_layer(0..2, 12), None);
        assert_restores(&before, after, replacement);
    }

    #[test]
    fn erasing_across_a_polygon_splits_it() {
        let before = cell([rect(12, 0, 0, 30, 10), rect(LAYER, 0, 0, 30, 10)]);
        let mut after = before.clone();
        let replacement = after
            .erase_boundary(&rect(LAYER, 10, -5, 15, 15))
            .expect("the layer changes");
        assert_eq!(areas(&after, LAYER), [100, 150]);
        assert_eq!(areas(&after, 12), [300]);
        assert_restores(&before, after, replacement);
    }

    #[test]
    fn erasing_the_middle_leaves_a_hole_that_merging_fills() {
        let mut cell = cell([rect(LAYER, 0, 0, 30, 30)]);
        let hole = rect(LAYER, 10, 10, 20, 20);
        cell.erase_boundary(&hole).unwrap();
        assert_eq!(areas(&cell, LAYER), [800]);
        assert_eq!(cell.boundaries_at(Point::new(15, 15)).count(), 0);

        cell.merge_boundary(rect(LAYER, 12, 12, 18, 18)).unwrap();
        assert_eq!(areas(&cell, LAYER), [36, 800]);

        cell.merge_boundary(hole).unwrap();
        assert_eq!(areas(&cell, LAYER), [900]);
    }

    #[test]
    fn erasing_everything_removes_the_polygons() {
        let before = cell([rect(LAYER, 0, 0, 10, 10), rect(LAYER, 5, 0, 15, 10)]);
        let mut after = before.clone();
        let replacement = after.erase_boundary(&rect(LAYER, 0, 0, 20, 20)).unwrap();
        assert!(after.elements.is_empty());
        assert_restores(&before, after, replacement);
    }

    #[test]
    fn erasing_empty_space_changes_nothing() {
        let before = cell([rect(LAYER, 0, 0, 10, 10)]);
        let mut after = before.clone();
        assert_eq!(after.erase_boundary(&rect(LAYER, 10, 0, 20, 10)), None);
        assert_eq!(after, before);
    }

    #[test]
    fn edited_polygons_are_closed_and_keep_their_datatype() {
        let mut original = rect(LAYER, 0, 0, 30, 30);
        original.datatype = 7;
        let mut cell = cell([original]);
        cell.erase_boundary(&rect(LAYER, 10, 10, 20, 20)).unwrap();
        cell.merge_boundary(rect(LAYER, 30, 0, 40, 10)).unwrap();
        for (_, boundary) in cell.boundaries_on(LAYER) {
            assert_eq!(boundary.datatype, 7);
            assert_eq!(boundary.coordinates.first(), boundary.coordinates.last());
        }
    }
}
