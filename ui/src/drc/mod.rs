pub mod live;

use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use gds::{Cell, EdgeRelation, Relation, RelationScanner, Rule, RuleFile, Scan};

use crate::units::format_length;

pub const RULES_PATH: &str = "../gds/rules/freepdk45.toml";

#[derive(Debug, Clone, Default, PartialEq)]
pub enum DrcStatus {
    #[default]
    NotRun,
    Running,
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
    pub description: Option<String>,
    pub violations: Vec<EdgeRelation>,
    pub skipped: usize,
}

impl DrcStatus {
    pub fn run(cell: &Cell, rules_path: &str, db_unit: f64) -> Self {
        println!("Running DRC on {}", cell.name);
        let status = Self::refresh(cell, rules_path, db_unit);
        for result in status.results() {
            result.print(db_unit);
        }
        match &status {
            Self::Finished { elapsed, .. } => println!(
                "DRC finished with {} violations in {elapsed:.2?}",
                status.violation_count()
            ),
            Self::Failed(error) => println!("{error}"),
            _ => {}
        }
        status
    }

    pub fn refresh(cell: &Cell, rules_path: &str, db_unit: f64) -> Self {
        let start = Instant::now();
        match RuleFile::read(rules_path) {
            Ok(file) => {
                let cell = file.prepare(cell);
                let results = file
                    .rules(db_unit)
                    .iter()
                    .map(|rule| check_rule(&cell, rule, db_unit))
                    .collect();
                let elapsed = start.elapsed();
                Self::Finished { results, elapsed }
            }
            Err(error) => Self::Failed(format!("Could not read {rules_path}: {error}")),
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

impl RuleResult {
    fn print(&self, db_unit: f64) {
        let length = |length: i32| format_length(length.into(), db_unit);
        for violation in &self.violations {
            let at = violation.first.start;
            println!(
                "{} failed at x {}, y {}: {}",
                self.name,
                length(at.x),
                length(at.y),
                length(violation.distance)
            );
        }
        if self.skipped > 0 {
            println!(
                "{} skipped {} shapes with diagonal edges",
                self.name, self.skipped
            );
        }
    }
}

pub fn find_violations(cell: &Cell, rule: &Rule, db_unit: f64) -> (Vec<EdgeRelation>, usize) {
    let scanner = RelationScanner::new(cell, rule.scan_distance(), db_unit);
    let (first, second) = rule.layers;
    match rule.relation {
        Relation::Width => failures(rule, scanner.widths(first)),
        Relation::Enclosure => failures(rule, scanner.enclosures(first, second)),
        Relation::Extension => failures(rule, scanner.extensions(first, second)),
        Relation::Space => failures(
            rule,
            match rule.wide {
                Some(wide) => scanner.wide_spaces(first, wide),
                None => scanner.spaces(first, second),
            },
        ),
        Relation::Overlap => {
            let mut scan = scanner.overlaps(first, second);
            if rule.max.is_some() {
                let full = scanner.full_overlaps(first, second);
                scan.relations.extend(full.relations);
            }
            failures(rule, scan)
        }
    }
}

fn failures<Elements: Ord>(rule: &Rule, scan: Scan<Elements>) -> (Vec<EdgeRelation>, usize) {
    let failed = rule.violations(&scan.relations).into_iter();
    let failed = failed.map(|(_, relation)| *relation);
    (failed.collect(), scan.unsupported.len())
}

fn check_rule(cell: &Cell, rule: &Rule, db_unit: f64) -> RuleResult {
    let (violations, skipped) = find_violations(cell, rule, db_unit);
    RuleResult {
        name: rule.name.clone(),
        description: rule.description.clone(),
        violations,
        skipped,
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
                description: None,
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
