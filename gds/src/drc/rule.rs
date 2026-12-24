use std::collections::BTreeMap;

use serde::Deserialize;

use super::{EdgeRelation, Relation, Wide};
use crate::{DbUnits, IntoDbUnits, Orientation};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sides {
    #[default]
    All,
    Opposite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub description: Option<String>,
    pub relation: Relation,
    pub layers: (i16, i16),
    pub min: Option<i32>,
    pub max: Option<i32>,
    pub sides: Sides,
    pub wide: Option<Wide>,
}

impl Rule {
    pub fn width(name: impl Into<String>, layer: i16, min: impl IntoDbUnits, db_unit: f64) -> Self {
        Self {
            name: name.into(),
            description: None,
            relation: Relation::Width,
            layers: (layer, layer),
            min: Some(min.into_db_units(db_unit)),
            max: None,
            sides: Sides::All,
            wide: None,
        }
    }

    pub fn space(
        name: impl Into<String>,
        first_layer: i16,
        second_layer: i16,
        min: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            description: None,
            relation: Relation::Space,
            layers: (first_layer, second_layer),
            min: Some(min.into_db_units(db_unit)),
            max: None,
            sides: Sides::All,
            wide: None,
        }
    }

    pub fn extension(
        name: impl Into<String>,
        layer: i16,
        past_layer: i16,
        min: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            description: None,
            relation: Relation::Extension,
            layers: (layer, past_layer),
            min: Some(min.into_db_units(db_unit)),
            max: None,
            sides: Sides::All,
            wide: None,
        }
    }

    pub fn enclosure(
        name: impl Into<String>,
        layer: i16,
        around_layer: i16,
        min: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            description: None,
            relation: Relation::Enclosure,
            layers: (layer, around_layer),
            min: Some(min.into_db_units(db_unit)),
            max: None,
            sides: Sides::All,
            wide: None,
        }
    }

    pub fn overlap(
        name: impl Into<String>,
        first_layer: i16,
        second_layer: i16,
        min: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            description: None,
            relation: Relation::Overlap,
            layers: (first_layer, second_layer),
            min: Some(min.into_db_units(db_unit)),
            max: None,
            sides: Sides::All,
            wide: None,
        }
    }

    pub fn check(&self, relation: &EdgeRelation) -> bool {
        !self.applies_to(relation)
            || self.min.is_none_or(|min| relation.distance >= min)
                && self.max.is_none_or(|max| relation.distance <= max)
    }

    pub fn violations<'a, Elements: Ord>(
        &self,
        relations: &'a [(Elements, EdgeRelation)],
    ) -> Vec<&'a (Elements, EdgeRelation)> {
        let failed = relations
            .iter()
            .filter(|(_, relation)| !self.check(relation));
        if self.sides == Sides::All {
            return failed.collect();
        }

        let mut by_elements: BTreeMap<&Elements, Vec<_>> = BTreeMap::new();
        for entry in failed {
            by_elements.entry(&entry.0).or_default().push(entry);
        }
        by_elements
            .into_values()
            .flat_map(|failed| {
                let count = |orientation| {
                    failed
                        .iter()
                        .filter(|(_, relation)| relation.second.orientation() == Some(orientation))
                        .count()
                };
                let vertical = count(Orientation::Vertical);
                let horizontal = count(Orientation::Horizontal);
                let judged = if vertical <= horizontal {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                };
                failed.into_iter().filter(move |(_, relation)| {
                    relation.distance < 0 || relation.second.orientation() == Some(judged)
                })
            })
            .collect()
    }

    pub fn on_opposite_sides(self) -> Self {
        Self {
            sides: Sides::Opposite,
            ..self
        }
    }

    pub fn for_wide(self, wide: Wide) -> Self {
        Self {
            wide: Some(wide),
            ..self
        }
    }

    pub fn with_max(self, max: impl IntoDbUnits, db_unit: f64) -> Self {
        Self {
            max: Some(max.into_db_units(db_unit)),
            ..self
        }
    }

    pub fn scan_distance(&self) -> DbUnits {
        match self.max {
            Some(_) => DbUnits(i32::MAX),
            None => DbUnits(self.min.unwrap_or(0)),
        }
    }

    fn applies_to(&self, relation: &EdgeRelation) -> bool {
        let (first, second) = (relation.first.layer, relation.second.layer);
        let reversible = match self.relation {
            Relation::Width | Relation::Space | Relation::Overlap => true,
            Relation::Extension | Relation::Enclosure => false,
        };
        self.relation == relation.relation
            && (self.layers == (first, second) || reversible && self.layers == (second, first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edge, Nm, Point, Um};

    const DB_UNIT: f64 = 1e-10;

    fn rule(layers: (i16, i16)) -> Rule {
        Rule {
            name: "min width".into(),
            description: None,
            relation: Relation::Width,
            layers,
            min: Some(650),
            max: None,
            sides: Sides::All,
            wide: None,
        }
    }

    fn width(distance: i32, layers: (i16, i16)) -> EdgeRelation {
        EdgeRelation::new(
            Edge::from_vertices(Point::new(0, 100), Point::new(0, 0), layers.0),
            Edge::from_vertices(Point::new(distance, 0), Point::new(distance, 100), layers.1),
            Relation::Width,
        )
    }

    #[test]
    fn width_rule_uses_one_layer_and_converts_its_value() {
        let rule = Rule::width("POLY.W", 9, Um(0.05), DB_UNIT);
        assert_eq!(rule.name, "POLY.W");
        assert_eq!(rule.relation, Relation::Width);
        assert_eq!(rule.layers, (9, 9));
        assert_eq!(rule.min, Some(500));
        assert_eq!(rule, Rule::width("POLY.W", 9, Nm(50.), DB_UNIT));
    }

    #[test]
    fn space_rule_checks_spaces_between_its_layers_only() {
        let rule = Rule::space("POLY.5", 9, 1, Um(0.05), DB_UNIT);
        assert_eq!(rule.relation, Relation::Space);
        assert_eq!(rule.layers, (9, 1));
        assert_eq!(rule.min, Some(500));

        let space = |distance, layers: (i16, i16)| {
            EdgeRelation::new(
                Edge::from_vertices(Point::new(0, 0), Point::new(0, 100), layers.0),
                Edge::from_vertices(Point::new(distance, 100), Point::new(distance, 0), layers.1),
                Relation::Space,
            )
        };
        assert!(!rule.check(&space(499, (9, 1))));
        assert!(!rule.check(&space(499, (1, 9))));
        assert!(rule.check(&space(500, (9, 1))));
        assert!(rule.check(&space(499, (9, 9))));
        assert!(rule.check(&width(499, (9, 1))));
    }

    #[test]
    fn extension_rule_depends_on_the_layer_order() {
        let rule = Rule::extension("POLY.3", 9, 1, Um(0.055), DB_UNIT);
        assert_eq!(rule.relation, Relation::Extension);
        assert_eq!(rule.min, Some(550));

        let extension = |distance, layers: (i16, i16)| {
            EdgeRelation::new(
                Edge::from_vertices(Point::new(distance, 0), Point::new(distance, 100), layers.0),
                Edge::from_vertices(Point::new(0, 0), Point::new(0, 100), layers.1),
                Relation::Extension,
            )
        };
        assert!(!rule.check(&extension(549, (9, 1))));
        assert!(!rule.check(&extension(0, (9, 1))));
        assert!(rule.check(&extension(550, (9, 1))));
        assert!(rule.check(&extension(549, (1, 9))));
    }

    #[test]
    fn check_fails_only_below_the_minimum() {
        let rule = rule((11, 11));
        assert!(!rule.check(&width(649, (11, 11))));
        assert!(rule.check(&width(650, (11, 11))));
        assert!(rule.check(&width(651, (11, 11))));
    }

    #[test]
    fn opposite_sides_need_only_one_good_pair() {
        let rule = Rule::enclosure("E", 11, 10, DbUnits(35), DB_UNIT).on_opposite_sides();
        let sides = |left: i32, right: i32, bottom: i32, top: i32| {
            let edge = |a: (i32, i32), b: (i32, i32), layer| {
                Edge::from_vertices(Point::new(a.0, a.1), Point::new(b.0, b.1), layer)
            };
            let around = |outer, inner| EdgeRelation::new(outer, inner, Relation::Enclosure);
            let relations = [
                around(edge((-left, 65), (-left, 0), 11), edge((0, 65), (0, 0), 10)),
                around(
                    edge((65 + right, 0), (65 + right, 65), 11),
                    edge((65, 0), (65, 65), 10),
                ),
                around(
                    edge((0, -bottom), (65, -bottom), 11),
                    edge((0, 0), (65, 0), 10),
                ),
                around(
                    edge((65, 65 + top), (0, 65 + top), 11),
                    edge((65, 65), (0, 65), 10),
                ),
            ]
            .map(|relation| (1, relation));
            let mut distances: Vec<_> = rule
                .violations(&relations)
                .iter()
                .map(|(_, relation)| relation.distance)
                .collect();
            distances.sort_unstable();
            distances
        };
        assert!(sides(35, 40, 0, 0).is_empty());
        assert!(sides(0, 10, 35, 35).is_empty());
        assert_eq!(sides(35, 10, 35, 20), [10]);
        assert_eq!(sides(0, 10, 35, 20), [20]);
        assert_eq!(sides(35, 35, -5, 0), [-5]);
    }

    #[test]
    fn opposite_sides_are_judged_per_polygon() {
        let rule = Rule::enclosure("E", 11, 10, DbUnits(35), DB_UNIT).on_opposite_sides();
        let flush = |vertical: bool| {
            let end = if vertical {
                Point::new(0, 65)
            } else {
                Point::new(65, 0)
            };
            EdgeRelation::new(
                Edge::from_vertices(Point::new(0, 0), end, 11),
                Edge::from_vertices(Point::new(0, 0), end, 10),
                Relation::Enclosure,
            )
        };
        assert!(
            rule.violations(&[(1, flush(true)), (2, flush(false))])
                .is_empty()
        );
        assert_eq!(
            rule.violations(&[(1, flush(true)), (1, flush(false))])
                .len(),
            1
        );
    }

    #[test]
    fn check_fails_above_the_maximum() {
        let exact = rule((10, 10)).with_max(DbUnits(650), DB_UNIT);
        assert!(!exact.check(&width(649, (10, 10))));
        assert!(exact.check(&width(650, (10, 10))));
        assert!(!exact.check(&width(651, (10, 10))));

        let only_max = Rule {
            min: None,
            ..exact.clone()
        };
        assert!(only_max.check(&width(1, (10, 10))));
        assert!(!only_max.check(&width(651, (10, 10))));
    }

    #[test]
    fn rules_with_a_maximum_scan_any_distance() {
        let rule = rule((10, 10));
        assert_eq!(rule.scan_distance(), DbUnits(650));
        let rule = rule.with_max(DbUnits(700), DB_UNIT);
        assert_eq!(rule.scan_distance(), DbUnits(i32::MAX));
    }

    #[test]
    fn check_passes_when_the_rule_is_for_other_layers() {
        assert!(rule((11, 11)).check(&width(100, (9, 9))));
        assert!(rule((10, 11)).check(&width(100, (11, 11))));
    }

    #[test]
    fn check_accepts_layers_in_either_order() {
        let rule = rule((10, 11));
        assert!(!rule.check(&width(100, (10, 11))));
        assert!(!rule.check(&width(100, (11, 10))));
    }
}
