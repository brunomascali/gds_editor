use std::{collections::HashMap, fs, io, path::Path};

use serde::Deserialize;

use super::Rule;
use crate::Length;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleFile {
    layers: HashMap<String, i16>,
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
    Space {
        name: String,
        layers: (String, String),
        min: Length,
    },
}

impl RuleFile {
    pub fn read(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::parse(&fs::read_to_string(path)?)
    }

    pub fn parse(text: &str) -> io::Result<Self> {
        let file: Self = toml::from_str(text).map_err(invalid)?;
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

    pub fn rules(&self, db_unit: f64) -> Vec<Rule> {
        self.rules
            .iter()
            .map(|rule| match rule {
                RuleDefinition::Width { name, layer, min } => {
                    Rule::width(name, self.layers[layer], *min, db_unit)
                }
                RuleDefinition::Space {
                    name,
                    layers: (first, second),
                    min,
                } => Rule::space(name, self.layers[first], self.layers[second], *min, db_unit),
            })
            .collect()
    }
}

impl RuleDefinition {
    fn name(&self) -> &str {
        match self {
            Self::Width { name, .. } | Self::Space { name, .. } => name,
        }
    }

    fn layers(&self) -> Vec<&String> {
        match self {
            Self::Width { layer, .. } => vec![layer],
            Self::Space {
                layers: (first, second),
                ..
            } => vec![first, second],
        }
    }
}

fn invalid(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Nm, Um};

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
    fn space_needs_exactly_two_layers() {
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
    fn invalid_lengths_are_reported() {
        let message = error("type = \"width\"\nlayer = \"poly\"\nmin = \"50\"");
        assert!(message.contains("invalid length \"50\""), "{message}");
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let error = RuleFile::read("does-not-exist.toml").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
