use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

use crate::{BooleanOperation, Cell, Element, combine};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Derivation {
    And(String, String),
    Or(String, String),
    Not(String, String),
    Xor(String, String),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct DerivedLayer {
    pub(super) layer: i16,
    operation: BooleanOperation,
    pub(super) inputs: (i16, i16),
}

impl Derivation {
    fn parts(&self) -> (BooleanOperation, &String, &String) {
        match self {
            Self::And(first, second) => (BooleanOperation::And, first, second),
            Self::Or(first, second) => (BooleanOperation::Or, first, second),
            Self::Not(first, second) => (BooleanOperation::Not, first, second),
            Self::Xor(first, second) => (BooleanOperation::Xor, first, second),
        }
    }
}

impl DerivedLayer {
    pub(super) fn add_to(&self, cell: &mut Cell) {
        let on = |layer| cell.boundaries_on(layer).map(|(_, boundary)| boundary);
        let boundaries = combine(
            on(self.inputs.0),
            on(self.inputs.1),
            self.operation,
            self.layer,
        );
        cell.elements
            .extend(boundaries.into_iter().map(Element::Boundary));
    }
}

pub(super) fn resolve(
    mut pending: BTreeMap<String, Derivation>,
    layers: &mut HashMap<String, i16>,
) -> Result<Vec<DerivedLayer>, String> {
    for (name, derivation) in &pending {
        if layers.contains_key(name) {
            return Err(format!(
                "\"{name}\" is defined in both [layers] and [derived]"
            ));
        }
        let (_, first, second) = derivation.parts();
        for input in [first, second] {
            if !layers.contains_key(input) && !pending.contains_key(input) {
                return Err(format!(
                    "derived layer \"{name}\" uses unknown layer \"{input}\""
                ));
            }
        }
    }

    let mut resolved = Vec::new();
    while !pending.is_empty() {
        let ready = pending.iter().find_map(|(name, derivation)| {
            let (operation, first, second) = derivation.parts();
            let inputs = (*layers.get(first)?, *layers.get(second)?);
            Some((name.clone(), operation, inputs))
        });
        let Some((name, operation, inputs)) = ready else {
            let names: Vec<_> = pending.keys().map(|name| format!("\"{name}\"")).collect();
            return Err(format!(
                "derived layers depend on themselves: {}",
                names.join(", ")
            ));
        };

        let layer = (i16::MIN..0)
            .rev()
            .find(|number| !layers.values().any(|used| used == number))
            .ok_or("too many derived layers")?;
        pending.remove(&name);
        layers.insert(name, layer);
        resolved.push(DerivedLayer {
            layer,
            operation,
            inputs,
        });
    }
    Ok(resolved)
}
