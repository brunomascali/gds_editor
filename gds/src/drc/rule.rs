use super::{EdgeRelation, Relation};
use crate::IntoDbUnits;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub relation: Relation,
    pub layers: (i16, i16),
    pub value: i32,
}

impl Rule {
    pub fn width(
        name: impl Into<String>,
        layer: i16,
        value: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            relation: Relation::Width,
            layers: (layer, layer),
            value: value.into_db_units(db_unit),
        }
    }

    pub fn space(
        name: impl Into<String>,
        first_layer: i16,
        second_layer: i16,
        value: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            relation: Relation::Space,
            layers: (first_layer, second_layer),
            value: value.into_db_units(db_unit),
        }
    }

    pub fn extension(
        name: impl Into<String>,
        layer: i16,
        past_layer: i16,
        value: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            relation: Relation::Extension,
            layers: (layer, past_layer),
            value: value.into_db_units(db_unit),
        }
    }

    pub fn enclosure(
        name: impl Into<String>,
        layer: i16,
        around_layer: i16,
        value: impl IntoDbUnits,
        db_unit: f64,
    ) -> Self {
        Self {
            name: name.into(),
            relation: Relation::Enclosure,
            layers: (layer, around_layer),
            value: value.into_db_units(db_unit),
        }
    }

    pub fn check(&self, relation: &EdgeRelation) -> bool {
        !self.applies_to(relation) || relation.distance >= self.value
    }

    fn applies_to(&self, relation: &EdgeRelation) -> bool {
        let (first, second) = (relation.first.layer, relation.second.layer);
        let reversible = match self.relation {
            Relation::Width | Relation::Space => true,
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
            relation: Relation::Width,
            layers,
            value: 650,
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
        assert_eq!(rule.value, 500);
        assert_eq!(rule, Rule::width("POLY.W", 9, Nm(50.), DB_UNIT));
    }

    #[test]
    fn space_rule_checks_spaces_between_its_layers_only() {
        let rule = Rule::space("POLY.5", 9, 1, Um(0.05), DB_UNIT);
        assert_eq!(rule.relation, Relation::Space);
        assert_eq!(rule.layers, (9, 1));
        assert_eq!(rule.value, 500);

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
        assert_eq!(rule.value, 550);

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
