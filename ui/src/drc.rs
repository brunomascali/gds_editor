use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use gds::{Cell, EdgeRelation, Relation, RelationScanner, Rule, RuleFile, Scan};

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
    pub violations: Vec<EdgeRelation>,
    pub skipped: usize,
}

impl DrcStatus {
    pub fn run(cell: &Cell, rules_path: &str, db_unit: f64) -> Self {
        println!("Running DRC on {}", cell.name);
        let status = Self::check(cell, rules_path, db_unit, print_failures);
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
        Self::check(cell, rules_path, db_unit, |_, _, _| {})
    }

    fn check(cell: &Cell, rules_path: &str, db_unit: f64, report: Report) -> Self {
        let start = Instant::now();
        match RuleFile::read(rules_path) {
            Ok(file) => {
                let cell = file.with_derived_layers(cell);
                let results = file
                    .rules(db_unit)
                    .iter()
                    .map(|rule| check_rule(&cell, rule, db_unit, report))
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

type Elements = (usize, Option<usize>);
type Report = fn(&Rule, &[(Elements, EdgeRelation)], &[usize]);

pub fn find_violations(
    cell: &Cell,
    rule: &Rule,
    db_unit: f64,
) -> (Vec<(Elements, EdgeRelation)>, Vec<usize>) {
    let scanner = RelationScanner::new(cell, rule.scan_distance(), db_unit);
    let (first, second) = rule.layers;
    let (relations, unsupported) = match rule.relation {
        Relation::Width => single(scanner.widths(first)),
        Relation::Enclosure => single(scanner.enclosures(first, second)),
        Relation::Extension => pair(scanner.extensions(first, second)),
        Relation::Space => pair(match rule.wide {
            Some(wide) => scanner.wide_spaces(first, wide),
            None => scanner.spaces(first, second),
        }),
        Relation::Overlap => {
            let mut scan = scanner.overlaps(first, second);
            if rule.max.is_some() {
                let full = scanner.full_overlaps(first, second);
                scan.relations.extend(full.relations);
            }
            pair(scan)
        }
    };
    let violations = rule.violations(&relations).into_iter().copied().collect();
    (violations, unsupported)
}

fn single(scan: Scan) -> (Vec<(Elements, EdgeRelation)>, Vec<usize>) {
    let relations = scan.relations.into_iter();
    let relations = relations.map(|(index, relation)| ((index, None), relation));
    (relations.collect(), scan.unsupported)
}

fn pair(scan: Scan<(usize, usize)>) -> (Vec<(Elements, EdgeRelation)>, Vec<usize>) {
    let relations = scan.relations.into_iter();
    let relations = relations.map(|((first, second), relation)| ((first, Some(second)), relation));
    (relations.collect(), scan.unsupported)
}

fn check_rule(cell: &Cell, rule: &Rule, db_unit: f64, report: Report) -> RuleResult {
    let (found, unsupported) = find_violations(cell, rule, db_unit);
    report(rule, &found, &unsupported);
    RuleResult {
        name: rule.name.clone(),
        violations: found.into_iter().map(|(_, relation)| relation).collect(),
        skipped: unsupported.len(),
    }
}

fn print_failures(rule: &Rule, found: &[(Elements, EdgeRelation)], unsupported: &[usize]) {
    for ((first, second), relation) in found {
        let second = second.map_or(String::new(), |second| format!(" - {second}"));
        println!(
            "{} failed on element {first}{second}: {}",
            rule.name, relation.distance
        );
    }
    if !unsupported.is_empty() {
        println!(
            "{} skipped elements with diagonal edges: {unsupported:?}",
            rule.name
        );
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
                .map(|rule| check_rule(&cell, rule, 1e-9, print_failures))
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
            check_rule(&cell, &rule, 1e-9, print_failures)
                .violations
                .len()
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
