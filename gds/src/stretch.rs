use crate::{
    BooleanOperation, Boundary, Cell, Direction, Edge, Element, Orientation, Point, Replacement,
    boolean::outlines, edit::combined,
};

impl Boundary {
    pub fn sides(&self) -> Vec<Edge> {
        outlines(self)
            .iter()
            .flat_map(|outline| {
                (0..outline.len()).map(|i| {
                    let end = outline[(i + 1) % outline.len()];
                    Edge::from_vertices(outline[i], end, self.layer)
                })
            })
            .collect()
    }

    pub fn stretch(&self, side: &Edge, position: i32, min_width: i32) -> Option<Vec<Boundary>> {
        let current = side.position()?;
        let outward = side.outward()?;
        let distance = i64::from(position) - i64::from(current);
        let distance = (distance * outward).max(-self.slack(side, min_width)?);
        if distance == 0 {
            return None;
        }

        let position = (i64::from(current) + distance * outward) as i32;
        let strip = match side.orientation()? {
            Orientation::Vertical => {
                Boundary::rectangle(self.layer, side.start, Point::new(position, side.end.y))
            }
            Orientation::Horizontal => {
                Boundary::rectangle(self.layer, side.start, Point::new(side.end.x, position))
            }
        }?;
        let operation = if distance > 0 {
            BooleanOperation::Or
        } else {
            BooleanOperation::Not
        };
        Some(combined([self], &strip, operation, self))
    }

    fn slack(&self, side: &Edge, min_width: i32) -> Option<i64> {
        let (direction, outward) = (side.direction()?, side.outward()?);
        let position = i64::from(side.position()?);
        let (low, high) = side.span()?;
        let depth = self
            .sides()
            .iter()
            .filter(|other| other.direction() == Some(direction.opposite()))
            .filter(|other| {
                other
                    .span()
                    .is_some_and(|(from, to)| from < high && low < to)
            })
            .filter_map(|other| Some((position - i64::from(other.position()?)) * outward))
            .filter(|&depth| depth > 0)
            .min()?;
        Some((depth - i64::from(min_width)).max(0))
    }
}

impl Edge {
    pub fn position(&self) -> Option<i32> {
        Some(match self.orientation()? {
            Orientation::Vertical => self.start.x,
            Orientation::Horizontal => self.start.y,
        })
    }

    pub fn span(&self) -> Option<(i32, i32)> {
        let (a, b) = match self.orientation()? {
            Orientation::Vertical => (self.start.y, self.end.y),
            Orientation::Horizontal => (self.start.x, self.end.x),
        };
        Some((a.min(b), a.max(b)))
    }

    fn outward(&self) -> Option<i64> {
        Some(match self.direction()? {
            Direction::Up | Direction::Left => 1,
            Direction::Down | Direction::Right => -1,
        })
    }
}

impl Cell {
    pub fn stretch(
        &mut self,
        index: usize,
        side: &Edge,
        position: i32,
        min_width: i32,
    ) -> Option<Replacement> {
        let Element::Boundary(boundary) = self.elements.get(index)? else {
            return None;
        };
        let stretched = boundary.stretch(side, position, min_width)?;
        Some(self.replace(vec![index], stretched))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYER: i16 = 11;

    fn rect(x0: i32, y0: i32, x1: i32, y1: i32) -> Boundary {
        Boundary::rectangle(LAYER, Point::new(x0, y0), Point::new(x1, y1)).unwrap()
    }

    fn polygon(points: &[(i32, i32)]) -> Boundary {
        Boundary {
            layer: LAYER,
            coordinates: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ..Default::default()
        }
    }

    fn side(boundary: &Boundary, direction: Direction, position: i32) -> Edge {
        *boundary
            .sides()
            .iter()
            .find(|side| side.direction() == Some(direction) && side.position() == Some(position))
            .expect("the polygon has this side")
    }

    fn assert_same_area(found: &[Boundary], expected: &[Boundary]) {
        let difference = crate::combine(found, expected, BooleanOperation::Xor, LAYER);
        assert!(difference.is_empty(), "{found:?}");
    }

    #[test]
    fn every_side_of_a_rectangle_can_be_dragged_both_ways() {
        let start = rect(0, 0, 100, 50);
        for (direction, position, target, expected) in [
            (Direction::Up, 100, 130, rect(0, 0, 130, 50)),
            (Direction::Up, 100, 70, rect(0, 0, 70, 50)),
            (Direction::Down, 0, -30, rect(-30, 0, 100, 50)),
            (Direction::Down, 0, 30, rect(30, 0, 100, 50)),
            (Direction::Left, 50, 80, rect(0, 0, 100, 80)),
            (Direction::Left, 50, 20, rect(0, 0, 100, 20)),
            (Direction::Right, 0, -20, rect(0, -20, 100, 50)),
            (Direction::Right, 0, 20, rect(0, 20, 100, 50)),
        ] {
            let mut reversed = start.clone();
            reversed.coordinates.reverse();
            for start in [&start, &reversed] {
                let side = side(start, direction, position);
                let stretched = start.stretch(&side, target, 5).unwrap();
                assert_same_area(&stretched, std::slice::from_ref(&expected));
            }
        }
    }

    #[test]
    fn a_side_stops_before_the_opposite_one() {
        let start = rect(0, 0, 100, 50);
        let right = side(&start, Direction::Up, 100);
        let stretched = start.stretch(&right, -500, 5).unwrap();
        assert_same_area(&stretched, &[rect(0, 0, 5, 50)]);

        let thin = rect(0, 0, 5, 50);
        let right = side(&thin, Direction::Up, 5);
        assert_eq!(thin.stretch(&right, 2, 5), None);
        assert_eq!(thin.stretch(&right, 5, 5), None);
    }

    #[test]
    fn dragging_the_notch_of_an_l_keeps_the_rest() {
        let l = polygon(&[(0, 0), (40, 0), (40, 10), (10, 10), (10, 50), (0, 50)]);
        let notch = side(&l, Direction::Left, 10);
        let wider = polygon(&[(0, 0), (40, 0), (40, 25), (10, 25), (10, 50), (0, 50)]);
        assert_same_area(&l.stretch(&notch, 25, 5).unwrap(), &[wider]);
        let thinner = polygon(&[(0, 0), (40, 0), (40, 5), (10, 5), (10, 50), (0, 50)]);
        assert_same_area(&l.stretch(&notch, -90, 5).unwrap(), &[thinner]);
    }

    #[test]
    fn the_cut_to_a_hole_is_not_a_side() {
        let plate = rect(0, 0, 90, 90);
        let ring = combined(
            [&plate],
            &rect(30, 30, 60, 60),
            BooleanOperation::Not,
            &plate,
        );
        let [ring] = ring.as_slice() else {
            panic!("expected one polygon")
        };
        assert_eq!(ring.sides().len(), 8);

        let left = side(ring, Direction::Down, 0);
        assert_eq!(left.span(), Some((0, 90)));
        let stretched = ring.stretch(&left, -10, 5).unwrap();
        assert_eq!(stretched.len(), 1);
        assert_eq!(stretched[0].area(), 100 * 90 - 900);

        let hole_left = side(ring, Direction::Up, 30);
        let stretched = ring.stretch(&hole_left, 40, 5).unwrap();
        assert_eq!(stretched[0].area(), 90 * 90 - 600);
    }

    #[test]
    fn stretching_in_a_cell_can_be_restored() {
        let mut other = rect(0, 0, 10, 10);
        other.datatype = 7;
        let before = Cell {
            name: "TOP".into(),
            elements: [other, rect(20, 0, 30, 10)].map(Element::Boundary).to_vec(),
        };
        let mut after = before.clone();
        let Element::Boundary(first) = &before.elements[0] else {
            unreachable!()
        };
        let right = side(first, Direction::Up, 10);
        let replacement = after.stretch(0, &right, 15, 5).unwrap();
        let Some(Element::Boundary(stretched)) = after.elements.last() else {
            unreachable!()
        };
        assert_eq!((stretched.area(), stretched.datatype), (150, 7));
        assert_eq!(after.stretch(9, &right, 15, 5), None);

        after.restore(replacement);
        assert_eq!(after, before);
    }
}
