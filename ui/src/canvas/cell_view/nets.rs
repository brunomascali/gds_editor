use std::{collections::HashSet, io, sync::Arc};

use gds::{Boundary, Element, Netlist, Rect, RuleFile};
use gpui_kit::{AppContext, Context};

use crate::{canvas::cell_view::CellView, drc::RULES_PATH};

pub(super) struct NetSeed {
    point: gds::Point,
    layer: Option<i16>,
}

pub(super) struct HighlightedNet {
    net: usize,
    pub(super) shapes: Arc<Vec<Boundary>>,
    pub(super) labels: Arc<HashSet<usize>>,
}

impl CellView {
    pub(super) fn find_nets(&mut self, cx: &mut Context<Self>) {
        let cell = self.expanded.cell.clone();
        let own_elements = self
            .library
            .read(cx)
            .cell(&self.current_cell)
            .map_or(0, |cell| cell.elements.len());
        let netlist = cx.background_spawn(async move {
            let rules = RuleFile::read(RULES_PATH)?;
            io::Result::Ok(Netlist::new(&rules, &cell, own_elements))
        });
        self.netlist_task = Some(cx.spawn(async move |this, cx| {
            let netlist = netlist.await;
            let _ = this.update(cx, |this, cx| {
                match netlist {
                    Ok(netlist) => this.netlist = Some(Arc::new(netlist)),
                    Err(error) => eprintln!("Could not read {RULES_PATH}: {error}"),
                }
                this.highlight_seed();
                cx.notify();
            });
        }));
    }

    pub fn netlist(&self) -> Option<&Arc<Netlist>> {
        self.netlist.as_ref()
    }

    pub fn highlighted_net(&self) -> Option<(&str, usize)> {
        let net = self.highlighted_net.as_ref()?.net;
        Some((self.netlist.as_ref()?.names.get(net)?, net))
    }

    fn highlight_seed(&mut self) {
        self.highlighted_net =
            self.net_seed
                .as_ref()
                .zip(self.netlist.as_ref())
                .and_then(|(seed, netlist)| {
                    let accepts = |layer| seed.layer.is_none_or(|seed| seed == layer);
                    let &(net, _) = netlist.nets_at(seed.point, accepts).first()?;
                    let shapes = Arc::new(netlist.shapes_of(net).cloned().collect());
                    let elements = self.expanded.cell.elements.iter().enumerate();
                    let labels = elements
                    .filter(|(_, element)| {
                        matches!(element, Element::Text(text) if netlist.has_label(net, text))
                    })
                    .map(|(index, _)| index)
                    .collect();
                    Some(HighlightedNet {
                        net,
                        shapes,
                        labels: Arc::new(labels),
                    })
                });
    }

    pub(super) fn net_click(&mut self, cx: &mut Context<Self>, point: gds::Point) {
        let nets = self.netlist.as_ref().map_or(vec![], |netlist| {
            netlist.nets_at(point, |layer| self.is_layer_visible(layer))
        });
        let current = self.highlighted_net.as_ref().map(|current| current.net);
        let next = nets
            .iter()
            .position(|&(net, _)| Some(net) == current)
            .map_or(0, |position| (position + 1) % nets.len());
        self.net_seed = match nets.get(next) {
            Some(&(_, layer)) => Some(NetSeed {
                point,
                layer: Some(layer),
            }),
            None => self
                .netlist
                .is_none()
                .then_some(NetSeed { point, layer: None }),
        };
        self.highlight_seed();
        cx.notify();
    }

    pub fn focused_transistor(&self) -> Option<usize> {
        let channel = self.focused_channel.as_ref()?;
        let transistors = &self.netlist.as_ref()?.transistors;
        transistors.iter().position(|t| t.channel == *channel)
    }

    pub fn focus_transistor(&mut self, index: usize, cx: &mut Context<Self>) {
        let transistor = self
            .netlist
            .as_ref()
            .and_then(|netlist| netlist.transistors.get(index));
        let Some(channel) = transistor.map(|transistor| transistor.channel.clone()) else {
            return;
        };
        if let Some(area) = Rect::around(channel.coordinates.iter().copied()) {
            self.look_at(cx, &area);
        }
        self.focused_channel = Some(channel);
        self.focused_violation = None;
        cx.notify();
    }
}
