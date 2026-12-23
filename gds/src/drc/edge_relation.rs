use crate::{Point, edge::Edge};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Width,
    Space,
    Extension,
    Enclosure,
    Overlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeRelation {
    pub first: Edge,
    pub second: Edge,
    pub relation: Relation,
    pub distance: i32,
}

impl EdgeRelation {
    pub fn new(first: Edge, second: Edge, relation: Relation) -> Self {
        let distance = match relation {
            Relation::Width => Self::compute_width(first, second),
            Relation::Space => Self::compute_space(first, second),
            Relation::Overlap => Self::compute_overlap(first, second),
            Relation::Extension | Relation::Enclosure => Self::compute_extension(first, second),
        }
        .unwrap();

        Self {
            first,
            second,
            relation,
            distance,
        }
    }

    pub fn region(&self) -> [Point; 4] {
        let (start, end) = match self.relation {
            Relation::Width | Relation::Space | Relation::Overlap => {
                (self.second.start, self.second.end)
            }
            Relation::Extension | Relation::Enclosure => (self.second.end, self.second.start),
        };
        [self.first.start, self.first.end, start, end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(start: (i32, i32), end: (i32, i32)) -> Edge {
        Edge::from_vertices(Point::new(start.0, start.1), Point::new(end.0, end.1), 1)
    }

    #[test]
    fn region_is_the_rectangle_between_the_edges() {
        let space = EdgeRelation::new(edge((0, 0), (0, 9)), edge((5, 9), (5, 0)), Relation::Space);
        assert_eq!(
            space.region(),
            [
                Point::new(0, 0),
                Point::new(0, 9),
                Point::new(5, 9),
                Point::new(5, 0),
            ]
        );
    }

    #[test]
    fn region_of_an_extension_does_not_cross_itself() {
        let extension = EdgeRelation::new(
            edge((9, 7), (0, 7)),
            edge((9, 5), (0, 5)),
            Relation::Extension,
        );
        assert_eq!(
            extension.region(),
            [
                Point::new(9, 7),
                Point::new(0, 7),
                Point::new(0, 5),
                Point::new(9, 5),
            ]
        );
    }
}
