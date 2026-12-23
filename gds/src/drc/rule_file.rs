use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::Path,
};

use serde::Deserialize;

use super::{
    Rule,
    derived::{self, Derivation, DerivedLayer},
};
use crate::{Cell, Length};

#[derive(Debug, Clone, PartialEq)]
pub struct RuleFile {
    layers: HashMap<String, i16>,
    derived: Vec<DerivedLayer>,
    rules: Vec<RuleDefinition>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    layers: HashMap<String, i16>,
    #[serde(default)]
    derived: BTreeMap<String, Derivation>,
    #[serde(default)]
    rules: Vec<RuleDefinition>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum RuleDefinition {
    Width {
        name: String,
        layer: String,
        min: Length,
    },
    Space(SpaceDefinition),
    Extension {
        name: String,
        layer: String,
        past: String,
        min: Length,
    },
    Enclosure {
        name: String,
        layer: String,
        around: String,
        min: Length,
    },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "SpaceFields")]
struct SpaceDefinition {
    name: String,
    layers: (String, String),
    min: Length,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpaceFields {
    name: String,
    layer: Option<String>,
    layers: Option<(String, String)>,
    min: Length,
}

impl TryFrom<SpaceFields> for SpaceDefinition {
    type Error = String;

    fn try_from(fields: SpaceFields) -> Result<Self, Self::Error> {
        let layers = match (fields.layer, fields.layers) {
            (Some(layer), None) => (layer.clone(), layer),
            (None, Some(layers)) => layers,
            _ => {
                return Err(format!(
                    "rule \"{}\" needs either layer or layers",
                    fields.name
                ));
            }
        };
        Ok(Self {
            name: fields.name,
            layers,
            min: fields.min,
        })
    }
}

impl RuleFile {
    pub fn read(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::parse(&fs::read_to_string(path)?)
    }

    pub fn parse(text: &str) -> io::Result<Self> {
        let Document {
            mut layers,
            derived,
            rules,
        } = toml::from_str(text).map_err(invalid)?;
        let derived = derived::resolve(derived, &mut layers).map_err(invalid)?;
        let file = Self {
            layers,
            derived,
            rules,
        };
        for rule in &file.rules {
            for layer in rule.layers() {
                if !file.layers.contains_key(layer) {
                    return Err(invalid(format!(
                        "rule \"{}\" uses unknown layer \"{layer}\"",
                        rule.name()
                    )));
                }
            }
        }
        Ok(file)
    }

    pub fn with_derived_layers(&self, cell: &Cell) -> Cell {
        let mut cell = cell.clone();
        for derived in &self.derived {
            derived.add_to(&mut cell);
        }
        cell
    }

    pub fn rules(&self, db_unit: f64) -> Vec<Rule> {
        self.rules
            .iter()
            .map(|rule| match rule {
                RuleDefinition::Width { name, layer, min } => {
                    Rule::width(name, self.layers[layer], *min, db_unit)
                }
                RuleDefinition::Space(SpaceDefinition {
                    name,
                    layers: (first, second),
                    min,
                }) => Rule::space(name, self.layers[first], self.layers[second], *min, db_unit),
                RuleDefinition::Enclosure {
                    name,
                    layer,
                    around,
                    min,
                } => Rule::enclosure(name, self.layers[layer], self.layers[around], *min, db_unit),
                RuleDefinition::Extension {
                    name,
                    layer,
                    past,
                    min,
                } => Rule::extension(name, self.layers[layer], self.layers[past], *min, db_unit),
            })
            .collect()
    }
}

impl RuleDefinition {
    fn name(&self) -> &str {
        match self {
            Self::Width { name, .. }
            | Self::Space(SpaceDefinition { name, .. })
            | Self::Extension { name, .. }
            | Self::Enclosure { name, .. } => name,
        }
    }

    fn layers(&self) -> Vec<&String> {
        match self {
            Self::Width { layer, .. } => vec![layer],
            Self::Space(SpaceDefinition {
                layers: (first, second),
                ..
            }) => vec![first, second],
            Self::Extension { layer, past, .. } => vec![layer, past],
            Self::Enclosure { layer, around, .. } => vec![layer, around],
        }
    }
}

fn invalid(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Boundary, Element, Nm, Point, RelationScanner, Um};

    const DB_UNIT: f64 = 1e-10;

    fn with_rule(rule: &str) -> io::Result<RuleFile> {
        RuleFile::parse(&format!(
            "[layers]\nactive = 1\npoly = 9\n\n[[rules]]\nname = \"R\"\n{rule}"
        ))
    }

    fn error(rule: &str) -> String {
        let error = with_rule(rule).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        error.to_string()
    }

    #[test]
    fn rules_keep_their_order_layers_and_values() {
        let file = RuleFile::parse(
            r#"
            [layers]
            active = 1
            poly = 9

            [[rules]]
            name = "POLY.1"
            type = "width"
            layer = "poly"
            min = "0.05um"

            [[rules]]
            name = "POLY.5"
            type = "space"
            layers = ["poly", "active"]
            min = "50nm"
            "#,
        )
        .unwrap();
        assert_eq!(
            file.rules(DB_UNIT),
            [
                Rule::width("POLY.1", 9, Um(0.05), DB_UNIT),
                Rule::space("POLY.5", 9, 1, Nm(50.), DB_UNIT),
            ]
        );
    }

    #[test]
    fn the_freepdk45_file_loads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/rules/freepdk45.toml");
        assert!(!RuleFile::read(path).unwrap().rules(DB_UNIT).is_empty());
    }

    #[test]
    fn values_follow_the_database_unit() {
        let file = with_rule("type = \"width\"\nlayer = \"poly\"\nmin = \"65nm\"").unwrap();
        assert_eq!(file.rules(1e-10)[0].value, 650);
        assert_eq!(file.rules(1e-9)[0].value, 65);
    }

    #[test]
    fn a_file_without_rules_is_empty() {
        let file = RuleFile::parse("[layers]\npoly = 9").unwrap();
        assert!(file.rules(DB_UNIT).is_empty());
    }

    #[test]
    fn unknown_layers_are_reported_with_their_rule() {
        assert_eq!(
            error("type = \"space\"\nlayers = [\"poly\", \"actve\"]\nmin = \"50nm\""),
            "rule \"R\" uses unknown layer \"actve\""
        );
    }

    #[test]
    fn missing_and_misspelled_fields_are_rejected() {
        let missing = error("type = \"width\"\nlayer = \"poly\"");
        assert!(missing.contains("missing field `min`"), "{missing}");

        let extra = error("type = \"width\"\nlayer = \"poly\"\nmin = \"50nm\"\nmax = \"1um\"");
        assert!(extra.contains("unknown field `max`"), "{extra}");

        let kind = error("type = \"widht\"\nlayer = \"poly\"\nmin = \"50nm\"");
        assert!(kind.contains("unknown variant `widht`"), "{kind}");
    }

    #[test]
    fn space_accepts_a_single_layer() {
        let file = with_rule("type = \"space\"\nlayer = \"poly\"\nmin = \"50nm\"").unwrap();
        assert_eq!(
            file.rules(DB_UNIT),
            [Rule::space("R", 9, 9, Nm(50.), DB_UNIT)]
        );
        assert_eq!(
            error("type = \"space\"\nlayer = \"ploy\"\nmin = \"50nm\""),
            "rule \"R\" uses unknown layer \"ploy\""
        );
    }

    #[test]
    fn space_needs_either_layer_or_layers() {
        for layers in ["", "layer = \"poly\"\nlayers = [\"poly\", \"active\"]"] {
            let message = error(&format!("type = \"space\"\nmin = \"50nm\"\n{layers}"));
            assert!(
                message.contains("rule \"R\" needs either layer or layers"),
                "{message}"
            );
        }
        let extra = error("type = \"space\"\nlayer = \"poly\"\nmin = \"50nm\"\nmax = \"1um\"");
        assert!(extra.contains("unknown field `max`"), "{extra}");
    }

    #[test]
    fn space_layers_must_be_a_pair() {
        for layers in ["[\"poly\"]", "[\"poly\", \"active\", \"poly\"]"] {
            assert!(
                with_rule(&format!(
                    "type = \"space\"\nlayers = {layers}\nmin = \"50nm\""
                ))
                .is_err()
            );
        }
    }

    #[test]
    fn extension_names_the_layer_it_goes_past() {
        let file =
            with_rule("type = \"extension\"\nlayer = \"poly\"\npast = \"active\"\nmin = \"55nm\"")
                .unwrap();
        assert_eq!(
            file.rules(DB_UNIT),
            [Rule::extension("R", 9, 1, Nm(55.), DB_UNIT)]
        );
        assert_eq!(
            error("type = \"extension\"\nlayer = \"poly\"\npast = \"actve\"\nmin = \"55nm\""),
            "rule \"R\" uses unknown layer \"actve\""
        );
    }

    #[test]
    fn enclosure_names_the_layer_it_goes_around() {
        let file =
            with_rule("type = \"enclosure\"\nlayer = \"active\"\naround = \"poly\"\nmin = \"5nm\"")
                .unwrap();
        assert_eq!(
            file.rules(DB_UNIT),
            [Rule::enclosure("R", 1, 9, Nm(5.), DB_UNIT)]
        );
        assert_eq!(
            error("type = \"enclosure\"\nlayer = \"active\"\naround = \"ploy\"\nmin = \"5nm\""),
            "rule \"R\" uses unknown layer \"ploy\""
        );
    }

    #[test]
    fn invalid_lengths_are_reported() {
        let message = error("type = \"width\"\nlayer = \"poly\"\nmin = \"50\"");
        assert!(message.contains("invalid length \"50\""), "{message}");
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let error = RuleFile::read("does-not-exist.toml").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    const LAYERS: &str = "[layers]\nactive = 1\npoly = 9\n\n[derived]\n";

    fn derived_error(derived: &str) -> String {
        RuleFile::parse(&format!("{LAYERS}{derived}"))
            .unwrap_err()
            .to_string()
    }

    fn rect(layer: i16, x0: i32, y0: i32, x1: i32, y1: i32) -> Element {
        Element::Boundary(Boundary {
            layer,
            coordinates: vec![
                Point::new(x0, y0),
                Point::new(x1, y0),
                Point::new(x1, y1),
                Point::new(x0, y1),
            ],
            ..Default::default()
        })
    }

    #[test]
    fn rules_can_check_derived_layers() {
        let file = RuleFile::parse(&format!(
            "{LAYERS}gate = {{ and = [\"poly\", \"active\"] }}\n
            [[rules]]\nname = \"R\"\ntype = \"width\"\nlayer = \"gate\"\nmin = \"50nm\""
        ))
        .unwrap();
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![rect(9, 40, -10, 50, 30), rect(1, 0, 0, 100, 20)],
        };
        let derived = file.with_derived_layers(&cell);
        assert_eq!(derived.elements[..2], cell.elements);

        let gate = file.rules(DB_UNIT)[0].layers.0;
        let widths = RelationScanner::new(&derived, Nm(50.), DB_UNIT).widths(gate);
        let distances: Vec<_> = widths.relations.iter().map(|(_, w)| w.distance).collect();
        assert_eq!(distances, [10, 20]);
    }

    #[test]
    fn derived_layers_can_use_each_other_in_any_order() {
        let file = RuleFile::parse(&format!(
            "{LAYERS}a = {{ not = [\"poly\", \"gate\"] }}\ngate = {{ and = [\"poly\", \"active\"] }}"
        ))
        .unwrap();
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![rect(9, 40, -10, 50, 30), rect(1, 0, 0, 100, 20)],
        };
        let area = |name: &str| -> i64 {
            file.with_derived_layers(&cell)
                .boundaries_on(file.layers[name])
                .map(|(_, boundary)| boundary.area())
                .sum()
        };
        assert_eq!(area("gate"), 200);
        assert_eq!(area("a"), 200);
        assert_ne!(file.layers["a"], file.layers["gate"]);
    }

    #[test]
    fn invalid_derived_layers_are_reported() {
        assert_eq!(
            derived_error("gate = { and = [\"poly\", \"actve\"] }"),
            "derived layer \"gate\" uses unknown layer \"actve\""
        );
        assert_eq!(
            derived_error("poly = { and = [\"poly\", \"active\"] }"),
            "\"poly\" is defined in both [layers] and [derived]"
        );
        assert_eq!(
            derived_error("a = { and = [\"poly\", \"b\"] }\nb = { or = [\"a\", \"active\"] }"),
            "derived layers depend on themselves: \"a\", \"b\""
        );
        let operation = derived_error("gate = { nand = [\"poly\", \"active\"] }");
        assert!(operation.contains("unknown variant `nand`"), "{operation}");
        derived_error("gate = { and = [\"poly\"] }");
    }
}
