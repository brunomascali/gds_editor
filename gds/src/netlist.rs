use std::collections::{BTreeSet, HashMap};

use crate::{
    BooleanOperation, Boundary, Cell, Edge, Element, Point, Rect, RuleFile, Text, combine,
};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Connection {
    pub cut: i16,
    pub joins: Vec<i16>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TransistorLayers {
    pub channel: i16,
    pub gate: i16,
    pub source_drain: i16,
    pub pmos_inside: i16,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Netlist {
    pub names: Vec<String>,
    pub shapes: Vec<NetShape>,
    pub transistors: Vec<Transistor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetShape {
    pub net: usize,
    pub boundary: Boundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransistorKind {
    Nmos,
    Pmos,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transistor {
    pub kind: TransistorKind,
    pub channel: Boundary,
    pub width: i32,
    pub length: i32,
    pub gate: usize,
    pub ends: [usize; 2],
}

struct Shape<'a> {
    boundary: &'a Boundary,
    bounds: Rect,
}

struct Groups(Vec<usize>);

impl Groups {
    fn find(&mut self, mut member: usize) -> usize {
        while self.0[member] != member {
            self.0[member] = self.0[self.0[member]];
            member = self.0[member];
        }
        member
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}

impl<'a> Shape<'a> {
    fn all_on(cell: &'a Cell, layer: i16) -> Vec<Self> {
        cell.boundaries_on(layer)
            .filter_map(|(_, boundary)| Self::new(boundary))
            .collect()
    }

    fn new(boundary: &'a Boundary) -> Option<Self> {
        let bounds = Rect::around(boundary.coordinates.iter().copied())?;
        Some(Self { boundary, bounds })
    }

    fn is_near(&self, other: &Self) -> bool {
        meet(&self.bounds, &other.bounds)
    }

    fn overlaps(&self, other: &Self) -> bool {
        if !self.is_near(other) {
            return false;
        }
        let Rect { min, max } = self.bounds;
        let middle = |a: i32, b: i32| ((i64::from(a) + i64::from(b)) / 2) as i32;
        let center = Point::new(middle(min.x, max.x), middle(min.y, max.y));
        if self.boundary.contains(center) && other.boundary.contains(center) {
            return true;
        }
        let points = &other.boundary.coordinates;
        let next = points.iter().cycle().skip(1);
        let has_edge_near = points
            .iter()
            .zip(next)
            .any(|(&a, &b)| Rect::around([a, b]).is_some_and(|side| meet(&side, &self.bounds)));
        has_edge_near
            && !combine(
                [self.boundary],
                [other.boundary],
                BooleanOperation::And,
                self.boundary.layer,
            )
            .is_empty()
    }

    fn inner_point(&self) -> Option<Point> {
        let corner = self
            .boundary
            .coordinates
            .iter()
            .min_by_key(|p| (p.x, p.y))?;
        Some(*corner + Point::new(1, 1))
    }
}

fn meet(a: &Rect, b: &Rect) -> bool {
    a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
}

fn shared_length(a: &Edge, b: &Edge) -> i64 {
    if a.position().is_none()
        || a.position() != b.position()
        || a.direction().map(|direction| direction.opposite()) != b.direction()
    {
        return 0;
    }
    a.span().zip(b.span()).map_or(0, |(a, b)| {
        (i64::from(a.1.min(b.1)) - i64::from(a.0.max(b.0))).max(0)
    })
}

impl Netlist {
    pub fn new(rules: &RuleFile, cell: &Cell, own_elements: usize) -> Self {
        let connections = rules.connections();
        let layers = rules.transistor_layers();
        let conducting: BTreeSet<i16> = connections
            .iter()
            .flat_map(|connection| connection.joins.iter().copied().chain([connection.cut]))
            .collect();
        let mut wanted = conducting.clone();
        wanted.extend(layers.iter().flat_map(|layers| {
            [
                layers.channel,
                layers.gate,
                layers.source_drain,
                layers.pmos_inside,
            ]
        }));
        let prepared = rules.prepare_layers(cell, &wanted);

        let mut first_on = HashMap::new();
        let mut shapes: Vec<Shape> = vec![];
        for &layer in &conducting {
            let start = shapes.len();
            shapes.extend(Shape::all_on(&prepared, layer));
            first_on.insert(layer, start..shapes.len());
        }
        let mut groups = Groups((0..shapes.len()).collect());
        for connection in connections {
            for cut in first_on[&connection.cut].clone() {
                for layer in &connection.joins {
                    for other in first_on[layer].clone() {
                        if shapes[cut].overlaps(&shapes[other]) {
                            groups.join(cut, other);
                        }
                    }
                }
            }
        }
        let mut numbers = HashMap::new();
        let nets: Vec<usize> = (0..shapes.len())
            .map(|shape| {
                let next = numbers.len();
                *numbers.entry(groups.find(shape)).or_insert(next)
            })
            .collect();

        let mut transistors = layers.map_or(vec![], |layers| {
            let range = |layer: i16| first_on.get(&layer).cloned().unwrap_or_default();
            let on = |layer| {
                let range = range(layer);
                (&shapes[range.clone()], &nets[range])
            };
            find_transistors(
                &Shape::all_on(&prepared, layers.channel),
                on(layers.gate),
                on(layers.source_drain),
                &Shape::all_on(&prepared, layers.pmos_inside),
            )
        });
        transistors.sort_by_key(|transistor| transistor.channel.lower_left().map(|p| (p.x, p.y)));

        let shapes: Vec<NetShape> = shapes
            .iter()
            .zip(&nets)
            .map(|(shape, &net)| NetShape {
                net,
                boundary: Boundary {
                    layer: rules.drawn_layer(shape.boundary.layer),
                    ..shape.boundary.clone()
                },
            })
            .collect();
        Self {
            names: names(
                &shapes,
                &supplies(&transistors, numbers.len()),
                cell,
                own_elements,
            ),
            shapes,
            transistors,
        }
    }

    pub fn nets_at(&self, point: Point, accepts: impl Fn(i16) -> bool) -> Vec<(usize, i16)> {
        let mut found: Vec<&NetShape> = self
            .shapes
            .iter()
            .filter(|shape| accepts(shape.boundary.layer) && shape.boundary.contains(point))
            .collect();
        found.sort_by_key(|shape| shape.boundary.area());
        let mut seen = BTreeSet::new();
        found
            .into_iter()
            .filter(|shape| seen.insert(shape.net))
            .map(|shape| (shape.net, shape.boundary.layer))
            .collect()
    }

    pub fn has_label(&self, net: usize, text: &Text) -> bool {
        self.shapes_of(net)
            .any(|shape| shape.layer == text.layer && is_on(shape, text.position))
    }

    pub fn shapes_of(&self, net: usize) -> impl Iterator<Item = &Boundary> {
        self.shapes
            .iter()
            .filter(move |shape| shape.net == net)
            .map(|shape| &shape.boundary)
    }
}

fn find_transistors(
    channels: &[Shape],
    (gates, gate_nets): (&[Shape], &[usize]),
    (ends, end_nets): (&[Shape], &[usize]),
    wells: &[Shape],
) -> Vec<Transistor> {
    channels
        .iter()
        .filter_map(|channel| {
            let inside = channel.inner_point()?;
            let gate = gates
                .iter()
                .position(|gate| gate.is_near(channel) && gate.boundary.contains(inside))?;

            let sides = channel.boundary.edges();
            let mut touched = BTreeSet::new();
            let mut contacts: Vec<(i64, usize)> = vec![];
            for (end, &net) in ends.iter().zip(end_nets) {
                if !end.is_near(channel) {
                    continue;
                }
                let edges = end.boundary.edges();
                let mut length = 0;
                for (index, side) in sides.iter().enumerate() {
                    let shared: i64 = edges.iter().map(|edge| shared_length(side, edge)).sum();
                    if shared > 0 {
                        touched.insert(index);
                        length += shared;
                    }
                }
                if length > 0 {
                    contacts.push((length, net));
                }
            }
            if touched.len() < 2 {
                return None;
            }
            contacts.sort_by_key(|&(length, _)| -length);
            let total: i64 = contacts.iter().map(|(length, _)| length).sum();
            let first = contacts.first()?.1;
            let second = contacts.get(1).map_or(first, |&(_, net)| net);
            let is_pmos = wells
                .iter()
                .any(|well| well.is_near(channel) && well.boundary.contains(inside));
            Some(Transistor {
                kind: if is_pmos {
                    TransistorKind::Pmos
                } else {
                    TransistorKind::Nmos
                },
                channel: channel.boundary.clone(),
                width: (total / 2) as i32,
                length: (2. * channel.boundary.area() as f64 / total as f64).round() as i32,
                gate: gate_nets[gate],
                ends: [first, second],
            })
        })
        .collect()
}

fn supplies(transistors: &[Transistor], count: usize) -> Vec<bool> {
    let mut kinds: Vec<Option<TransistorKind>> = vec![None; count];
    let mut supplies = vec![true; count];
    for transistor in transistors {
        supplies[transistor.gate] = false;
        for net in transistor.ends {
            let kind = *kinds[net].get_or_insert(transistor.kind);
            supplies[net] &= kind == transistor.kind;
        }
    }
    supplies
}

fn is_on(boundary: &Boundary, point: Point) -> bool {
    [(0, 0), (0, -1), (-1, 0), (-1, -1)]
        .into_iter()
        .any(|(x, y)| boundary.contains(point + Point::new(x, y)))
}

fn names(shapes: &[NetShape], supplies: &[bool], cell: &Cell, own_elements: usize) -> Vec<String> {
    let count = supplies.len();
    let mut own: Vec<Option<&str>> = vec![None; count];
    let mut inner: Vec<Vec<&str>> = vec![vec![]; count];
    for (index, element) in cell.elements.iter().enumerate() {
        let Element::Text(text) = element else {
            continue;
        };
        let net = shapes
            .iter()
            .find(|shape| {
                shape.boundary.layer == text.layer && is_on(&shape.boundary, text.position)
            })
            .map(|shape| shape.net);
        let Some(net) = net.filter(|_| !text.text.is_empty()) else {
            continue;
        };
        if index < own_elements {
            own[net].get_or_insert(&text.text);
        } else {
            inner[net].push(&text.text);
        }
    }
    let mut unnamed = 0;
    own.into_iter()
        .zip(inner)
        .zip(supplies)
        .map(|((own, inner), &is_supply)| {
            let shared = match inner.as_slice() {
                [first, others @ ..] if is_supply => {
                    others.iter().all(|other| other == first).then_some(*first)
                }
                _ => None,
            };
            own.or(shared).map_or_else(
                || {
                    unnamed += 1;
                    format!("net{unnamed}")
                },
                str::to_string,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> RuleFile {
        RuleFile::read(concat!(env!("CARGO_MANIFEST_DIR"), "/rules/freepdk45.toml")).unwrap()
    }

    fn rect(layer: i16, x0: i32, y0: i32, x1: i32, y1: i32) -> Element {
        let rectangle = Boundary::rectangle(layer, Point::new(x0, y0), Point::new(x1, y1));
        rectangle.unwrap().into()
    }

    fn label(name: &str, x: i32, y: i32) -> Element {
        Element::Text(Text {
            layer: 11,
            text: name.into(),
            position: Point::new(x, y),
            ..Default::default()
        })
    }

    fn netlist(elements: Vec<Element>, own_elements: usize) -> Netlist {
        let cell = Cell {
            name: "TOP".into(),
            elements,
        };
        Netlist::new(&rules(), &cell, own_elements)
    }

    fn net_at(netlist: &Netlist, layer: i16, x: i32, y: i32) -> usize {
        netlist.nets_at(Point::new(x, y), |other| other == layer)[0].0
    }

    #[test]
    fn metals_connect_only_through_a_via() {
        let crossing = vec![rect(11, 0, 0, 100, 10), rect(13, 40, -50, 50, 50)];
        let apart = netlist(crossing.clone(), 2);
        assert_ne!(net_at(&apart, 11, 5, 5), net_at(&apart, 13, 45, 40));

        let mut joined = crossing;
        joined.push(rect(12, 42, 2, 48, 8));
        let joined = netlist(joined, 3);
        assert_eq!(net_at(&joined, 11, 5, 5), net_at(&joined, 13, 45, 40));
        assert_eq!(joined.names.len(), 1);
        assert_eq!(joined.shapes_of(0).count(), 3);
    }

    #[test]
    fn a_contact_at_the_edge_of_a_wire_still_connects() {
        let found = netlist(vec![rect(11, 0, 0, 100, 10), rect(10, 95, 2, 120, 8)], 2);
        assert_eq!(found.names.len(), 1);
        let found = netlist(vec![rect(11, 0, 0, 100, 10), rect(10, 101, 2, 120, 8)], 2);
        assert_eq!(found.names.len(), 2);
    }

    #[test]
    fn a_net_goes_around_a_corner_without_taking_what_is_inside() {
        let found = netlist(
            vec![
                rect(11, 0, 0, 100, 10),
                rect(11, 0, 0, 10, 100),
                rect(10, 60, 60, 66, 66),
            ],
            3,
        );
        assert_ne!(net_at(&found, 11, 5, 90), net_at(&found, 10, 63, 63));
    }

    fn transistor(well: bool) -> Vec<Element> {
        let mut elements = vec![rect(1, 0, 0, 100, 40), rect(9, 45, -20, 55, 60)];
        if well {
            elements.push(rect(3, -20, -20, 120, 60));
        }
        elements
    }

    #[test]
    fn poly_across_active_is_a_transistor() {
        for (well, kind) in [(false, TransistorKind::Nmos), (true, TransistorKind::Pmos)] {
            let found = netlist(transistor(well), 3);
            let [transistor] = found.transistors.as_slice() else {
                panic!("{:?}", found.transistors);
            };
            assert_eq!(transistor.kind, kind);
            assert_eq!((transistor.width, transistor.length), (40, 10));
            assert_eq!(transistor.gate, net_at(&found, 9, 50, -10));
            let mut ends = transistor.ends;
            ends.sort_unstable();
            let mut sides = [net_at(&found, 1, 5, 5), net_at(&found, 1, 95, 5)];
            sides.sort_unstable();
            assert_eq!(ends, sides);
            assert_ne!(ends[0], ends[1]);
        }
    }

    #[test]
    fn poly_over_the_end_of_active_is_not_a_transistor() {
        let found = netlist(vec![rect(1, 0, 0, 50, 40), rect(9, 45, -20, 55, 60)], 2);
        assert_eq!(found.transistors, []);
    }

    #[test]
    fn labels_name_nets_and_the_ones_of_the_cell_come_first() {
        let mut elements: Vec<Element> = (0..3)
            .map(|i| rect(11, 0, i * 100, 100, i * 100 + 10))
            .collect();
        elements.push(label("OUT", 5, 10));
        let own = elements.len();
        elements.extend([
            label("A", 50, 5),
            label("VDD", 5, 105),
            label("VDD", 50, 105),
            label("A", 5, 205),
            label("ZN", 50, 205),
        ]);
        let found = netlist(elements, own);
        let Element::Text(vdd) = label("VDD", 50, 110) else {
            unreachable!()
        };
        assert!(found.has_label(net_at(&found, 11, 5, 105), &vdd));
        assert!(!found.has_label(net_at(&found, 11, 5, 5), &vdd));
        let name = |y| found.names[net_at(&found, 11, 5, y)].as_str();
        assert_eq!((name(5), name(105)), ("OUT", "VDD"));
        assert_eq!(name(205), "net1");
    }

    #[test]
    fn only_supplies_take_the_name_of_an_inner_label() {
        let mut elements = transistor(false);
        elements.extend([
            rect(10, 5, 10, 15, 20),
            rect(11, 0, 5, 20, 25),
            rect(10, 45, -15, 55, -5),
            rect(11, 40, -20, 60, 0),
        ]);
        let own = elements.len();
        elements.extend([label("VSS", 10, 10), label("A", 50, -10)]);
        let found = netlist(elements, own);
        assert_eq!(found.names[net_at(&found, 11, 10, 10)], "VSS");
        assert!(found.names[net_at(&found, 11, 50, -10)].starts_with("net"));
    }

    #[test]
    fn the_and_gate_has_six_transistors_and_its_pins() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/testdata/AND2_X1.gds");
        let library = crate::read_file(path).unwrap();
        let cell = &library.cells[0];
        let found = Netlist::new(&rules(), cell, cell.elements.len());
        let mut list: Vec<String> = found
            .transistors
            .iter()
            .map(|t| {
                let mut ends = t.ends.map(|net| found.names[net].as_str());
                ends.sort_unstable();
                format!(
                    "{:?} {} {} {} {}",
                    t.kind,
                    t.width,
                    t.length,
                    found.names[t.gate],
                    ends.join(" ")
                )
            })
            .collect();
        list.sort();
        assert_eq!(
            list,
            [
                "Nmos 2100 500 A1 net1 net2",
                "Nmos 2100 500 A2 VSS net2",
                "Nmos 4150 500 net1 VSS ZN",
                "Pmos 3150 500 A1 VDD net1",
                "Pmos 3150 500 A2 VDD net1",
                "Pmos 6300 500 net1 VDD ZN",
            ]
        );
    }
}
