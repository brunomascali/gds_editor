use std::{
    cell::OnceCell,
    collections::{BTreeSet, HashSet},
};

use gds::{
    BooleanOperation, Boundary, Cell, Edge, EdgeRelation, Element, Point, Rect, Replacement, Rule,
    RuleFile, combine,
};

use crate::{drc::find_violations, units::format_length};

#[derive(Debug, Clone, PartialEq)]
pub struct LiveViolation {
    pub rule: String,
    pub relation: EdgeRelation,
    min: Option<i32>,
    max: Option<i32>,
}

pub struct Change {
    before: Cell,
    after: Cell,
    removed: Vec<Boundary>,
    added: Vec<Boundary>,
}

impl LiveViolation {
    pub fn text(&self, db_unit: f64) -> String {
        let length = |length: i32| format_length(length.into(), db_unit);
        let distance = self.relation.distance;
        match (self.min, self.max) {
            (Some(min), _) if distance < min => {
                format!("{}: {}, min {}", self.rule, length(distance), length(min))
            }
            (_, Some(max)) if max > 0 => {
                format!("{}: {}, max {}", self.rule, length(distance), length(max))
            }
            _ => format!("{}: not allowed here", self.rule),
        }
    }

    fn excess(&self) -> i64 {
        let distance = i64::from(self.relation.distance);
        let below = self.min.map_or(0, |min| i64::from(min) - distance);
        let above = self.max.map_or(0, |max| distance - i64::from(max));
        below.max(above)
    }
}

impl Change {
    pub fn new(before: Cell, edit: impl FnOnce(&mut Cell) -> Option<Replacement>) -> Option<Self> {
        let mut after = before.clone();
        let Replacement {
            elements, added, ..
        } = edit(&mut after)?;
        let boundaries = |elements: &[Element]| {
            elements
                .iter()
                .filter_map(|element| match element {
                    Element::Boundary(boundary) => Some(boundary.clone()),
                    _ => None,
                })
                .collect()
        };
        Some(Self {
            removed: boundaries(&elements),
            added: boundaries(&after.elements[after.elements.len() - added..]),
            before,
            after,
        })
    }

    pub fn new_violations(&self, file: &RuleFile, db_unit: f64) -> Vec<LiveViolation> {
        let layers: BTreeSet<i16> = self
            .removed
            .iter()
            .chain(&self.added)
            .map(|boundary| boundary.layer)
            .collect();
        let Some(area) = self.area(&layers) else {
            return vec![];
        };
        let file = file.affected_by(&layers);
        let rules = file.rules(db_unit);
        let reach = rules.iter().flat_map(|rule| [rule.min, rule.max]);
        let area = grown(&area, reach.flatten().max().unwrap_or(0));
        let inputs = file.input_layers();
        let nearby = |cell| file.with_derived_layers(&nearby(cell, &inputs, &area));
        let after = nearby(&self.after);
        let before = OnceCell::new();

        rules
            .iter()
            .flat_map(|rule| {
                let failed = failures(&after, rule, db_unit);
                let known: HashSet<_> = if failed.is_empty() {
                    HashSet::new()
                } else {
                    let before = before.get_or_init(|| nearby(&self.before));
                    failures(before, rule, db_unit).iter().map(key).collect()
                };
                failed
                    .into_iter()
                    .filter(move |relation| !known.contains(&key(relation)))
                    .map(|relation| LiveViolation {
                        rule: rule.name.clone(),
                        relation,
                        min: rule.min,
                        max: rule.max,
                    })
            })
            .collect()
    }

    fn area(&self, layers: &BTreeSet<i16>) -> Option<Rect> {
        let changed = layers.iter().flat_map(|&layer| {
            let on_layer = |boundary: &&Boundary| boundary.layer == layer;
            combine(
                self.removed.iter().filter(on_layer),
                self.added.iter().filter(on_layer),
                BooleanOperation::Xor,
                layer,
            )
        });
        bounds(changed.flat_map(|boundary| boundary.coordinates))
    }
}

pub fn worst_of_each_rule(violations: &[LiveViolation]) -> Vec<&LiveViolation> {
    let mut worst: Vec<&LiveViolation> = vec![];
    for violation in violations {
        match worst.iter_mut().find(|other| other.rule == violation.rule) {
            Some(other) if violation.excess() > other.excess() => *other = violation,
            Some(_) => {}
            None => worst.push(violation),
        }
    }
    worst
}

fn failures(cell: &Cell, rule: &Rule, db_unit: f64) -> Vec<EdgeRelation> {
    let (violations, _) = find_violations(cell, rule, db_unit);
    violations
        .into_iter()
        .map(|(_, relation)| relation)
        .collect()
}

fn key(relation: &EdgeRelation) -> [Edge; 2] {
    let mut edges = [relation.first, relation.second];
    edges.sort_unstable_by_key(|edge| {
        let (start, end) = (edge.start, edge.end);
        (edge.layer, start.x, start.y, end.x, end.y)
    });
    edges
}

fn nearby(cell: &Cell, layers: &BTreeSet<i16>, area: &Rect) -> Cell {
    let is_near = |element: &&Element| {
        let Element::Boundary(boundary) = element else {
            return false;
        };
        layers.contains(&boundary.layer)
            && bounds(boundary.coordinates.iter().copied()).is_some_and(|bounds| {
                bounds.min.x <= area.max.x
                    && area.min.x <= bounds.max.x
                    && bounds.min.y <= area.max.y
                    && area.min.y <= bounds.max.y
            })
    };
    Cell {
        name: cell.name.clone(),
        elements: cell.elements.iter().filter(is_near).cloned().collect(),
    }
}

fn bounds(points: impl IntoIterator<Item = Point>) -> Option<Rect> {
    points
        .into_iter()
        .map(|point| Rect {
            min: point,
            max: point,
        })
        .reduce(|a, b| Rect {
            min: Point::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
            max: Point::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
        })
}

fn grown(area: &Rect, distance: i32) -> Rect {
    Rect {
        min: Point::new(
            area.min.x.saturating_sub(distance),
            area.min.y.saturating_sub(distance),
        ),
        max: Point::new(
            area.max.x.saturating_add(distance),
            area.max.y.saturating_add(distance),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB_UNIT: f64 = 1e-10;
    const RULES: &str = r#"
        [layers]
        metal1 = 11
        via1 = 12
        metal2 = 13

        [derived]
        loose_via = { not = ["via1", "metal1"] }

        [[rules]]
        name = "WIDTH"
        type = "width"
        layer = "metal1"
        min = "70nm"

        [[rules]]
        name = "SPACE"
        type = "space"
        layer = "metal1"
        min = "65nm"

        [[rules]]
        name = "VIA"
        type = "width"
        layer = "loose_via"
        max = "0nm"

        [[rules]]
        name = "METAL2"
        type = "width"
        layer = "metal2"
        min = "70nm"
    "#;

    fn rect(layer: i16, x0: i32, y0: i32, x1: i32, y1: i32) -> Boundary {
        Boundary::rectangle(layer, Point::new(x0, y0), Point::new(x1, y1)).unwrap()
    }

    fn cell(boundaries: &[Boundary]) -> Cell {
        Cell {
            name: "TOP".into(),
            elements: boundaries.iter().cloned().map(Element::Boundary).collect(),
        }
    }

    fn violations(
        others: &[Boundary],
        removed: Option<Boundary>,
        added: Option<Boundary>,
    ) -> Vec<String> {
        let before = cell(&[others, removed.as_slice()].concat());
        let indices = removed.iter().map(|_| others.len()).collect();
        let change = Change::new(before, |cell| {
            Some(cell.replace(indices, added.into_iter().collect()))
        })
        .unwrap();
        let file = RuleFile::parse(RULES).unwrap();
        let violations = change.new_violations(&file, DB_UNIT);
        let mut texts: Vec<_> = worst_of_each_rule(&violations)
            .iter()
            .map(|violation| violation.text(DB_UNIT))
            .collect();
        texts.sort_unstable();
        texts
    }

    #[test]
    fn a_new_shape_reports_the_rules_it_breaks() {
        let others = [rect(11, 0, 0, 1000, 1000)];
        let add = |shape| violations(&others, None, Some(shape));
        assert!(add(rect(11, 1650, 0, 2650, 1000)).is_empty());
        assert_eq!(
            add(rect(11, 1500, 0, 2500, 1000)),
            ["SPACE: 0.0500 µm, min 0.0650 µm"]
        );
        assert_eq!(
            add(rect(11, 1500, 0, 1600, 1000)),
            [
                "SPACE: 0.0500 µm, min 0.0650 µm",
                "WIDTH: 0.0100 µm, min 0.0700 µm"
            ]
        );
        assert_eq!(
            add(rect(12, 1500, 0, 2500, 1000)),
            ["VIA: not allowed here"]
        );
    }

    #[test]
    fn existing_violations_are_left_out() {
        let others = [
            rect(11, 0, 0, 100, 1000),
            rect(11, 300, 0, 1300, 1000),
            rect(13, 0, 0, 100, 1000),
        ];
        let far = violations(&others, None, Some(rect(11, 2000, 0, 3000, 1000)));
        assert!(far.is_empty(), "{far:?}");
        let near = violations(&others, None, Some(rect(11, 1700, 0, 2700, 1000)));
        assert_eq!(near, ["SPACE: 0.0400 µm, min 0.0650 µm"]);
    }

    #[test]
    fn moving_metal_off_a_via_is_reported() {
        let via = [rect(12, 100, 100, 800, 800)];
        let (metal, moved) = (rect(11, 0, 0, 1000, 1000), rect(11, 500, 0, 1500, 1000));
        assert_eq!(
            violations(&via, Some(metal.clone()), Some(moved)),
            ["VIA: not allowed here"]
        );
        let grown = rect(11, 0, 0, 1200, 1000);
        assert!(violations(&via, Some(metal.clone()), Some(grown)).is_empty());
        assert!(violations(&via, Some(metal.clone()), Some(metal)).is_empty());
    }
}
