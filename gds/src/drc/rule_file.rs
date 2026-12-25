use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::Path,
};

use serde::Deserialize;

use super::{
    Relation, Rule, Sides, Wide,
    derived::{self, Derivation, DerivedLayer},
};
use crate::{
    BooleanOperation, Boundary, Cell, Element, IntoDbUnits, Length, combine,
    netlist::{Connection, TransistorLayers},
};

const LENGTH_TOLERANCE_NM: f64 = 1e-6;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleFile {
    layers: HashMap<String, i16>,
    derived: Vec<DerivedLayer>,
    rules: Vec<RuleDefinition>,
    connections: Vec<Connection>,
    transistors: Option<TransistorLayers>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransistorNames {
    channel: String,
    gate: String,
    source_drain: String,
    pmos_inside: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    layers: HashMap<String, i16>,
    #[serde(default)]
    derived: BTreeMap<String, Derivation>,
    #[serde(default)]
    connections: BTreeMap<String, Vec<String>>,
    transistors: Option<TransistorNames>,
    #[serde(default)]
    rules: Vec<RuleDefinition>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum RuleDefinition {
    Width {
        name: String,
        description: Option<String>,
        layer: String,
        min: Option<Length>,
        max: Option<Length>,
    },
    Space(SpaceDefinition),
    Extension {
        name: String,
        description: Option<String>,
        layer: String,
        past: String,
        min: Option<Length>,
        max: Option<Length>,
    },
    Enclosure {
        name: String,
        description: Option<String>,
        layer: String,
        around: String,
        min: Option<Length>,
        max: Option<Length>,
        #[serde(default)]
        sides: Sides,
    },
    Overlap {
        name: String,
        description: Option<String>,
        layers: (String, String),
        min: Option<Length>,
        max: Option<Length>,
    },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "SpaceFields")]
struct SpaceDefinition {
    name: String,
    description: Option<String>,
    layers: (String, String),
    min: Length,
    wider_than: Option<Length>,
    longer_than: Option<Length>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpaceFields {
    name: String,
    description: Option<String>,
    layer: Option<String>,
    layers: Option<(String, String)>,
    min: Length,
    wider_than: Option<Length>,
    longer_than: Option<Length>,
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
        let wide = fields.wider_than.is_some() || fields.longer_than.is_some();
        if wide && layers.0 != layers.1 {
            return Err(format!(
                "rule \"{}\" can use wider_than and longer_than on a single layer only",
                fields.name
            ));
        }
        Ok(Self {
            name: fields.name,
            description: fields.description,
            layers,
            min: fields.min,
            wider_than: fields.wider_than,
            longer_than: fields.longer_than,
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
            connections,
            transistors,
            rules,
        } = toml::from_str(text).map_err(invalid)?;
        let derived = derived::resolve(derived, &mut layers).map_err(invalid)?;
        let layer = |section: &str, name: &String| {
            layers
                .get(name)
                .copied()
                .ok_or_else(|| invalid(format!("[{section}] uses unknown layer \"{name}\"")))
        };
        let connections = connections
            .iter()
            .map(|(cut, joins)| {
                Ok(Connection {
                    cut: layer("connections", cut)?,
                    joins: joins
                        .iter()
                        .map(|name| layer("connections", name))
                        .collect::<io::Result<_>>()?,
                })
            })
            .collect::<io::Result<_>>()?;
        let transistors = transistors
            .map(|names| {
                let layer = |name| layer("transistors", name);
                io::Result::Ok(TransistorLayers {
                    channel: layer(&names.channel)?,
                    gate: layer(&names.gate)?,
                    source_drain: layer(&names.source_drain)?,
                    pmos_inside: layer(&names.pmos_inside)?,
                })
            })
            .transpose()?;
        let file = Self {
            layers,
            derived,
            rules,
            connections,
            transistors,
        };
        for rule in &file.rules {
            rule.check_limits().map_err(invalid)?;
            for layer in <[_; 2]>::from(rule.layers()) {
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

    pub fn prepare(&self, cell: &Cell) -> Cell {
        let used: BTreeSet<i16> = self.layers.values().copied().collect();
        let mut prepared = Cell {
            name: cell.name.clone(),
            elements: cell
                .layers()
                .intersection(&used)
                .flat_map(|&layer| merged(cell, layer))
                .map(Element::Boundary)
                .collect(),
        };
        for derived in &self.derived {
            derived.add_to(&mut prepared);
        }
        prepared
    }

    pub(crate) fn connections(&self) -> &[Connection] {
        &self.connections
    }

    pub(crate) fn transistor_layers(&self) -> Option<TransistorLayers> {
        self.transistors
    }

    pub(crate) fn drawn_layer(&self, layer: i16) -> i16 {
        self.derived
            .iter()
            .find(|derived| derived.layer == layer)
            .map_or(layer, |derived| self.drawn_layer(derived.inputs.0))
    }

    pub(crate) fn prepare_layers(&self, cell: &Cell, wanted: &BTreeSet<i16>) -> Cell {
        let needed = self.with_inputs(wanted.clone());
        let mut file = self.clone();
        file.layers.retain(|_, layer| needed.contains(layer));
        file.derived
            .retain(|derived| needed.contains(&derived.layer));
        file.prepare(cell)
    }

    fn with_inputs(&self, mut needed: BTreeSet<i16>) -> BTreeSet<i16> {
        for derived in self.derived.iter().rev() {
            if needed.contains(&derived.layer) {
                needed.extend(<[_; 2]>::from(derived.inputs));
            }
        }
        needed
    }

    pub fn affected_by(&self, changed: &BTreeSet<i16>) -> Self {
        let mut affected = changed.clone();
        for derived in &self.derived {
            let (first, second) = derived.inputs;
            if affected.contains(&first) || affected.contains(&second) {
                affected.insert(derived.layer);
            }
        }
        let rules: Vec<_> = self
            .rules
            .iter()
            .filter(|rule| {
                self.layer_numbers(rule)
                    .iter()
                    .any(|l| affected.contains(l))
            })
            .cloned()
            .collect();

        let mut file = Self {
            layers: self.layers.clone(),
            derived: self.derived.clone(),
            rules,
            connections: vec![],
            transistors: None,
        };
        let needed = file.input_layers();
        file.derived
            .retain(|derived| needed.contains(&derived.layer));
        file
    }

    pub fn input_layers(&self) -> BTreeSet<i16> {
        let used = self.rules.iter().flat_map(|rule| self.layer_numbers(rule));
        self.with_inputs(used.collect())
    }

    fn layer_numbers(&self, rule: &RuleDefinition) -> [i16; 2] {
        <[_; 2]>::from(rule.layers()).map(|name| self.layers[name])
    }

    pub fn rules(&self, db_unit: f64) -> Vec<Rule> {
        self.rules
            .iter()
            .map(|rule| {
                let (first, second) = rule.layers();
                let (min, max) = rule.limits();
                Rule {
                    name: rule.name().to_string(),
                    description: rule.description().cloned(),
                    relation: rule.relation(),
                    layers: (self.layers[first], self.layers[second]),
                    min: min.map(|min| min.into_db_units(db_unit)),
                    max: max.map(|max| max.into_db_units(db_unit)),
                    sides: rule.sides(),
                    wide: rule.wide(db_unit),
                }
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
            | Self::Enclosure { name, .. }
            | Self::Overlap { name, .. } => name,
        }
    }

    fn description(&self) -> Option<&String> {
        match self {
            Self::Width { description, .. }
            | Self::Space(SpaceDefinition { description, .. })
            | Self::Extension { description, .. }
            | Self::Enclosure { description, .. }
            | Self::Overlap { description, .. } => description.as_ref(),
        }
    }

    fn relation(&self) -> Relation {
        match self {
            Self::Width { .. } => Relation::Width,
            Self::Space(_) => Relation::Space,
            Self::Extension { .. } => Relation::Extension,
            Self::Enclosure { .. } => Relation::Enclosure,
            Self::Overlap { .. } => Relation::Overlap,
        }
    }

    fn layers(&self) -> (&String, &String) {
        match self {
            Self::Width { layer, .. } => (layer, layer),
            Self::Extension { layer, past, .. } => (layer, past),
            Self::Enclosure { layer, around, .. } => (layer, around),
            Self::Space(SpaceDefinition {
                layers: (first, second),
                ..
            })
            | Self::Overlap {
                layers: (first, second),
                ..
            } => (first, second),
        }
    }

    fn limits(&self) -> (Option<Length>, Option<Length>) {
        match self {
            Self::Width { min, max, .. }
            | Self::Extension { min, max, .. }
            | Self::Enclosure { min, max, .. }
            | Self::Overlap { min, max, .. } => (*min, *max),
            Self::Space(SpaceDefinition { min, .. }) => (Some(*min), None),
        }
    }

    fn sides(&self) -> Sides {
        match self {
            Self::Enclosure { sides, .. } => *sides,
            _ => Sides::All,
        }
    }

    fn wide(&self, db_unit: f64) -> Option<Wide> {
        let Self::Space(space) = self else {
            return None;
        };
        let limit = |length: Option<Length>| length.map_or(0, |l| l.into_db_units(db_unit));
        (space.wider_than.is_some() || space.longer_than.is_some()).then(|| Wide {
            wider_than: limit(space.wider_than),
            longer_than: limit(space.longer_than),
        })
    }

    fn check_limits(&self) -> Result<(), String> {
        match self.limits() {
            (None, None) => Err(format!("rule \"{}\" needs min or max", self.name())),
            (Some(min), Some(max)) if min.nanometers() > max.nanometers() + LENGTH_TOLERANCE_NM => {
                Err(format!("rule \"{}\" has min above max", self.name()))
            }
            _ => Ok(()),
        }
    }
}

fn merged(cell: &Cell, layer: i16) -> Vec<Boundary> {
    let (straight, slanted): (Vec<_>, Vec<_>) = cell
        .boundaries_on(layer)
        .map(|(_, boundary)| boundary)
        .partition(|boundary| {
            let edges = boundary.edges();
            edges.iter().all(|edge| edge.orientation().is_some())
        });
    let mut merged = combine(straight, [], BooleanOperation::Or, layer);
    merged.extend(slanted.into_iter().cloned());
    merged
}

fn invalid(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Nm, Point, RelationScanner, Um};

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
        let rules = RuleFile::read(path).unwrap().rules(DB_UNIT);
        assert!(!rules.is_empty());
        for rule in rules {
            let description = rule.description.unwrap_or_default();
            assert!(!description.is_empty(), "{}", rule.name);
            if let Some(min) = rule.min.filter(|&min| min > 0) {
                let value = match f64::from(min) / 10. {
                    nm if nm < 1000. => format!(": {nm} nm"),
                    nm => format!(": {} µm", nm / 1000.),
                };
                assert!(
                    description.ends_with(&value),
                    "{}: {description}",
                    rule.name
                );
            }
        }
    }

    #[test]
    fn connections_and_transistors_need_known_layers() {
        let error = |section: &str| {
            let text = format!("[layers]\npoly = 9\ncontact = 10\n\n{section}");
            RuleFile::parse(&text).unwrap_err().to_string()
        };
        assert_eq!(
            error("[connections]\ncontact = [\"poly\", \"metal1\"]"),
            "[connections] uses unknown layer \"metal1\""
        );
        assert_eq!(
            error(
                "[transistors]\nchannel = \"poly\"\ngate = \"gate\"\nsource_drain = \"poly\"\npmos_inside = \"poly\""
            ),
            "[transistors] uses unknown layer \"gate\""
        );
    }

    #[test]
    fn values_follow_the_database_unit() {
        let file = with_rule("type = \"width\"\nlayer = \"poly\"\nmin = \"65nm\"").unwrap();
        assert_eq!(file.rules(1e-10)[0].min, Some(650));
        assert_eq!(file.rules(1e-9)[0].min, Some(65));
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
        assert!(missing.contains("rule \"R\" needs min or max"), "{missing}");

        let extra = error("type = \"width\"\nlayer = \"poly\"\nmin = \"50nm\"\nmxa = \"1um\"");
        assert!(extra.contains("unknown field `mxa`"), "{extra}");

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
    fn overlap_needs_two_layers() {
        let file = with_rule("type = \"overlap\"\nlayers = [\"poly\", \"active\"]\nmin = \"5nm\"")
            .unwrap();
        assert_eq!(
            file.rules(DB_UNIT),
            [Rule::overlap("R", 9, 1, Nm(5.), DB_UNIT)]
        );
        let single = error("type = \"overlap\"\nlayer = \"poly\"\nmin = \"5nm\"");
        assert!(single.contains("unknown field `layer`"), "{single}");
    }

    #[test]
    fn rules_accept_a_minimum_a_maximum_or_both() {
        let limits = |limits: &str| {
            let rule = &with_rule(&format!("type = \"width\"\nlayer = \"poly\"\n{limits}"))
                .unwrap()
                .rules(DB_UNIT)[0];
            (rule.min, rule.max)
        };
        assert_eq!(limits("min = \"65nm\""), (Some(650), None));
        assert_eq!(limits("max = \"65nm\""), (None, Some(650)));
        assert_eq!(
            limits("min = \"0.065um\"\nmax = \"65nm\""),
            (Some(650), Some(650))
        );
        assert_eq!(limits("max = \"0nm\""), (None, Some(0)));
        assert_eq!(
            error("type = \"width\"\nlayer = \"poly\"\nmin = \"1um\"\nmax = \"65nm\""),
            "rule \"R\" has min above max"
        );
    }

    #[test]
    fn enclosure_can_ask_for_opposite_sides() {
        let text = "type = \"enclosure\"\nlayer = \"active\"\naround = \"poly\"\nmin = \"5nm\"";
        let sides =
            |extra: &str| with_rule(&format!("{text}\n{extra}")).map(|f| f.rules(DB_UNIT)[0].sides);
        assert_eq!(sides("").unwrap(), Sides::All);
        assert_eq!(sides("sides = \"all\"").unwrap(), Sides::All);
        assert_eq!(sides("sides = \"opposite\"").unwrap(), Sides::Opposite);
        assert!(sides("sides = \"left\"").is_err());
    }

    #[test]
    fn space_can_apply_to_wide_shapes_only() {
        let text = "type = \"space\"\nmin = \"90nm\"\nwider_than = \"90nm\"";
        let file = with_rule(&format!(
            "{text}\nlayer = \"poly\"\nlonger_than = \"0.9um\""
        ))
        .unwrap();
        assert_eq!(
            file.rules(DB_UNIT)[0].wide,
            Some(Wide {
                wider_than: 900,
                longer_than: 9000
            })
        );
        let two = error(&format!("{text}\nlayers = [\"poly\", \"active\"]"));
        assert!(two.contains("on a single layer only"), "{two}");
    }

    #[test]
    fn every_type_of_rule_can_have_a_description() {
        for rule in [
            "type = \"width\"\nlayer = \"poly\"",
            "type = \"space\"\nlayer = \"poly\"",
            "type = \"extension\"\nlayer = \"poly\"\npast = \"active\"",
            "type = \"enclosure\"\nlayer = \"active\"\naround = \"poly\"",
            "type = \"overlap\"\nlayers = [\"poly\", \"active\"]",
        ] {
            let rule = format!("{rule}\nmin = \"5nm\"");
            let description = |rule: &str| {
                let rules = with_rule(rule).unwrap().rules(DB_UNIT);
                rules[0].description.clone()
            };
            assert_eq!(description(&rule), None);
            assert_eq!(
                description(&format!("{rule}\ndescription = \"Why\"")),
                Some("Why".to_string())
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
        let prepared = file.prepare(&cell);
        let gate = file.rules(DB_UNIT)[0].layers.0;
        let widths = RelationScanner::new(&prepared, Nm(50.), DB_UNIT).widths(gate);
        let distances: Vec<_> = widths.relations.iter().map(|(_, w)| w.distance).collect();
        assert_eq!(distances, [10, 20]);
    }

    #[test]
    fn touching_shapes_of_one_layer_are_merged() {
        let file = RuleFile::parse(LAYERS).unwrap();
        let slanted = Element::Boundary(Boundary {
            layer: 9,
            coordinates: vec![Point::new(20, 0), Point::new(30, 0), Point::new(20, 10)],
            ..Default::default()
        });
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![
                rect(9, 0, 0, 10, 10),
                rect(9, 10, 0, 20, 10),
                rect(1, 5, 0, 15, 10),
                slanted,
                rect(77, 0, 0, 10, 10),
            ],
        };
        let prepared = file.prepare(&cell);
        let areas = |layer| -> Vec<i64> {
            prepared
                .boundaries_on(layer)
                .map(|(_, boundary)| boundary.area())
                .collect()
        };
        assert_eq!(areas(9), [200, 50]);
        assert_eq!(areas(1), [100]);
        assert!(areas(77).is_empty());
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
            file.prepare(&cell)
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
