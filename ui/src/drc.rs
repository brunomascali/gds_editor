use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use gds::{Cell, EdgeRelation, Relation, RelationScanner, Rule, RuleFile};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum DrcStatus {
    #[default]
    NotRun,
    Outdated,
    Failed(String),
    Finished {
        results: Vec<RuleResult>,
        elapsed: Duration,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleResult {
    pub name: String,
    pub violations: Vec<EdgeRelation>,
    pub skipped: usize,
}

impl DrcStatus {
    pub fn run(cell: &Cell, rules_path: &str, db_unit: f64) -> Self {
        let start = Instant::now();
        match RuleFile::read(rules_path) {
            Ok(file) => {
                println!("Running DRC on {}", cell.name);
                let cell = file.with_derived_layers(cell);
                let results = file
                    .rules(db_unit)
                    .iter()
                    .map(|rule| check_rule(&cell, rule, db_unit))
                    .collect();
                let elapsed = start.elapsed();
                let status = Self::Finished { results, elapsed };
                println!(
                    "DRC finished with {} violations in {elapsed:.2?}",
                    status.violation_count()
                );
                status
            }
            Err(error) => {
                println!("Error reading {rules_path}: {error}");
                Self::Failed(format!("Could not read {rules_path}: {error}"))
            }
        }
    }

    pub fn invalidate(&mut self) {
        if matches!(self, Self::Finished { .. }) {
            *self = Self::Outdated;
        }
    }

    pub fn results(&self) -> &[RuleResult] {
        match self {
            Self::Finished { results, .. } => results,
            _ => &[],
        }
    }

    pub fn violation_count(&self) -> usize {
        self.results()
            .iter()
            .map(|result| result.violations.len())
            .sum()
    }

    pub fn has_skipped(&self) -> bool {
        self.results().iter().any(|result| result.skipped > 0)
    }

    pub fn has_visible_violations(&self, hidden_rules: &HashSet<String>) -> bool {
        self.results()
            .iter()
            .any(|result| !result.violations.is_empty() && !hidden_rules.contains(&result.name))
    }

    pub fn visible_violations(&self, hidden_rules: &HashSet<String>) -> Vec<EdgeRelation> {
        self.results()
            .iter()
            .filter(|result| !hidden_rules.contains(&result.name))
            .flat_map(|result| result.violations.iter().copied())
            .collect()
    }
}

fn check_rule(cell: &Cell, rule: &Rule, db_unit: f64) -> RuleResult {
    let scanner = RelationScanner::new(cell, rule.scan_distance(), db_unit);
    let (relations, unsupported): (Vec<_>, _) = match rule.relation {
        Relation::Width => {
            let scan = scanner.widths(rule.layers.0);
            let relations = scan
                .relations
                .into_iter()
                .map(|(index, width)| (index.to_string(), width))
                .collect();
            (relations, scan.unsupported)
        }
        Relation::Space => {
            let scan = match rule.wide {
                Some(wide) => scanner.wide_spaces(rule.layers.0, wide),
                None => scanner.spaces(rule.layers.0, rule.layers.1),
            };
            let relations = scan
                .relations
                .into_iter()
                .map(|((first, second), space)| (format!("{first} - {second}"), space))
                .collect();
            (relations, scan.unsupported)
        }
        Relation::Overlap => {
            let mut scan = scanner.overlaps(rule.layers.0, rule.layers.1);
            if rule.max.is_some() {
                let full = scanner.full_overlaps(rule.layers.0, rule.layers.1);
                scan.relations.extend(full.relations);
            }
            let relations = scan
                .relations
                .into_iter()
                .map(|((first, second), overlap)| (format!("{first} - {second}"), overlap))
                .collect();
            (relations, scan.unsupported)
        }
        Relation::Enclosure => {
            let scan = scanner.enclosures(rule.layers.0, rule.layers.1);
            let relations = scan
                .relations
                .into_iter()
                .map(|(index, enclosure)| (index.to_string(), enclosure))
                .collect();
            (relations, scan.unsupported)
        }
        Relation::Extension => {
            let scan = scanner.extensions(rule.layers.0, rule.layers.1);
            let relations = scan
                .relations
                .into_iter()
                .map(|((first, second), extension)| (format!("{first} - {second}"), extension))
                .collect();
            (relations, scan.unsupported)
        }
    };

    let mut violations = vec![];
    for (elements, relation) in rule.violations(&relations) {
        violations.push(*relation);
        println!(
            "{} failed on element {elements}: {}",
            rule.name, relation.distance
        );
    }
    if !unsupported.is_empty() {
        println!(
            "{} skipped elements with diagonal edges: {unsupported:?}",
            rule.name
        );
    }

    RuleResult {
        name: rule.name.clone(),
        violations,
        skipped: unsupported.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gds::{Boundary, DbUnits, Element, Point, Sides};

    fn polygon(points: &[(i32, i32)]) -> Element {
        Element::Boundary(Boundary {
            layer: 9,
            coordinates: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ..Default::default()
        })
    }

    fn status() -> DrcStatus {
        let cell = Cell {
            name: "TOP".into(),
            elements: vec![
                polygon(&[(0, 0), (40, 0), (40, 200), (0, 200)]),
                polygon(&[(70, 0), (170, 0), (170, 200), (70, 200)]),
                polygon(&[(1000, 0), (1100, 0), (1000, 100)]),
            ],
        };
        let rules = [
            Rule::width("W", 9, DbUnits(50), 1e-9),
            Rule::space("S", 9, 9, DbUnits(50), 1e-9),
        ];
        DrcStatus::Finished {
            results: rules
                .iter()
                .map(|rule| check_rule(&cell, rule, 1e-9))
                .collect(),
            elapsed: Duration::ZERO,
        }
    }

    #[test]
    fn violations_are_grouped_by_rule() {
        let status = status();
        let found: Vec<_> = status
            .results()
            .iter()
            .map(|result| {
                let distances: Vec<_> = result.violations.iter().map(|v| v.distance).collect();
                (result.name.as_str(), distances, result.skipped)
            })
            .collect();
        assert_eq!(found, [("W", vec![40], 1), ("S", vec![30], 1)]);
        assert_eq!(status.violation_count(), 2);
        assert!(status.has_skipped());
    }

    #[test]
    fn a_maximum_of_zero_forbids_any_overlap() {
        let on = |layer, points: &[(i32, i32)]| match polygon(points) {
            Element::Boundary(boundary) => Element::Boundary(Boundary { layer, ..boundary }),
            element => element,
        };
        let square = |x0, y0, x1, y1| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let violations = |second: [(i32, i32); 4]| {
            let cell = Cell {
                name: "TOP".into(),
                elements: vec![on(3, &square(0, 0, 100, 100)), on(2, &second)],
            };
            let rule = Rule {
                name: "WELL.1".into(),
                relation: Relation::Overlap,
                layers: (3, 2),
                min: None,
                max: Some(0),
                sides: Sides::All,
                wide: None,
            };
            check_rule(&cell, &rule, 1e-9).violations.len()
        };
        assert_eq!(violations(square(0, 100, 100, 200)), 0);
        assert_eq!(violations(square(0, 95, 100, 200)), 1);
        assert_eq!(violations(square(20, 20, 40, 40)), 1);
        assert_eq!(violations(square(20, -20, 40, 140)), 1);
    }

    #[test]
    fn hidden_rules_are_not_highlighted() {
        let distances = |hidden: &[&str]| -> Vec<i32> {
            let hidden = hidden.iter().map(|name| name.to_string()).collect();
            status()
                .visible_violations(&hidden)
                .iter()
                .map(|violation| violation.distance)
                .collect()
        };
        assert_eq!(distances(&[]), [40, 30]);
        assert_eq!(distances(&["W"]), [30]);
        assert!(distances(&["W", "S"]).is_empty());

        let hide = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        assert!(status().has_visible_violations(&hide(&["W"])));
        assert!(!status().has_visible_violations(&hide(&["W", "S"])));
    }

    #[test]
    fn editing_only_invalidates_finished_results() {
        let mut finished = status();
        finished.invalidate();
        assert_eq!(finished, DrcStatus::Outdated);

        let mut not_run = DrcStatus::NotRun;
        not_run.invalidate();
        assert_eq!(not_run, DrcStatus::NotRun);
    }

    #[test]
    fn an_unreadable_rules_file_fails() {
        let status = DrcStatus::run(&Cell::default(), "does-not-exist.toml", 1e-9);
        assert!(matches!(status, DrcStatus::Failed(_)));
    }
}
