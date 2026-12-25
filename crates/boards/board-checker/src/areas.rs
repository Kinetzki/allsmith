//! Copper areas that overlap, stay empty or lead nowhere.

use std::{cell::OnceCell, collections::BTreeSet};

use allsmith_copper_geometry::{Piece, RegionMap};
use allsmith_electronics_model::{Area, AreaKind, Bounds, CopperLayer, Layer, NetName, Patch, Point, Region};
use allsmith_electronics_state::{BoardItem, BoardRule, FilledArea};

use crate::{
    findings::{Finding, Findings, MOST_COUNTED},
    ground::{Ground, is_pad},
    lines::{Line, lines},
    nearest::Nearest,
};

pub fn check(ground: &Ground, findings: &mut Findings) {
    check_overlaps(ground, findings);
    check_connections(ground, findings);
    for filled in ground.state.areas.iter().filter(|filled| filled.pieces.is_empty()) {
        findings.add(BoardRule::AreaNotFilled, || empty(ground, filled));
    }
}

/// An area with what decides how it gets along with others.
struct Claim<'a> {
    area: &'a Area,
    net: Option<&'a NetName>,
    priority: u32,
    bounds: Bounds,
    map: OnceCell<RegionMap>,
}

/// Between areas of one net and priority, neither gives way. KiCad already counts a border or corner that they share.
fn check_overlaps(ground: &Ground, findings: &mut Findings) {
    let claims = ground.state.board.areas.iter().filter_map(|area| {
        let AreaKind::Copper { net, priority, .. } = &area.kind else { return None };
        let bounds = Bounds::of(area.outline.iter().copied())?;
        Some(Claim { area, net: net.as_ref(), priority: *priority, bounds, map: OnceCell::new() })
    });
    let claims: Vec<_> = claims.collect();
    let mut count = 0;
    for (index, own) in claims.iter().enumerate() {
        for other in &claims[index + 1..] {
            let Some(layer) = own.shared_layer(other, ground.state.board.copper_layers) else { continue };
            let Some((side, others)) = own.meets(other).zip(Some(other)).or_else(|| other.meets(own).zip(Some(own)))
            else {
                continue;
            };
            findings.add(BoardRule::ZonesIntersect, || Finding {
                items: vec![BoardItem::Area(own.area.id), BoardItem::Area(other.area.id)],
                at: others.place_on(side),
                layer: Some(Layer::Copper(layer)),
                sizes: None,
                text: format!(
                    "{} and {} overlap, but neither goes first",
                    ground.area(own.area.id),
                    ground.area(other.area.id)
                ),
            });
            count += 1;
            if count == MOST_COUNTED {
                return findings.cut_short(BoardRule::ZonesIntersect);
            }
        }
    }
}

impl Claim<'_> {
    /// One where neither would give way to the other.
    fn shared_layer(&self, other: &Self, copper_layers: u8) -> Option<CopperLayer> {
        // Grown, because bounds that only share a border do not overlap.
        let are_near = self.bounds.grown(1).overlaps(&other.bounds);
        if self.net != other.net || self.priority != other.priority || !are_near {
            return None;
        }
        self.area.layers.copper(copper_layers).find(|layer| other.area.layers.contains(Layer::Copper(*layer)))
    }

    /// The first side of this one that touches the other or lies in it.
    fn meets(&self, other: &Self) -> Option<Line> {
        let region = || Region { outline: other.area.outline.clone(), holes: other.area.cutouts.clone() };
        let map = other.map.get_or_init(|| RegionMap::new(&[region()]));
        self.sides().find(|side| !map.touched_by(side, 0).is_empty())
    }

    /// The point of the line that is nearest to the border of this area.
    fn place_on(&self, [from, to]: Line) -> Point {
        Nearest::to_lines(&Patch::line(from, to, 0), self.sides()).map_or(from, |nearest| nearest.own)
    }

    fn sides(&self) -> impl Iterator<Item = Line> + Clone {
        std::iter::once(&self.area.outline).chain(&self.area.cutouts).flat_map(|ring| lines(ring))
    }
}

/// As in KiCad, copper is connected when it leads to a pad. An area without a net never does.
fn check_connections(ground: &Ground, findings: &mut Findings) {
    let areas = &ground.state.areas;
    let nets: BTreeSet<_> = areas.iter().filter_map(|filled| filled.net.as_ref()).collect();
    let leads_to_pad = |shape: &usize| ground.copper.shapes().get(*shape).is_some_and(|shape| is_pad(shape.item));
    let groups = nets.into_iter().flat_map(|net| ground.copper.groups(net));
    let loose = groups.filter(|group| !group.shapes.iter().any(leads_to_pad)).flat_map(|group| group.pieces);
    let without_net = areas.iter().enumerate().filter(|(_, filled)| filled.net.is_none());
    let mut pieces: Vec<Piece> = loose.chain(without_net.map(|(area, _)| Piece { area, piece: 0 })).collect();
    pieces.sort_unstable();
    for Piece { area, piece } in pieces {
        let Some(filled) = areas.get(area) else { continue };
        let Some(corner) = filled.pieces.get(piece).and_then(|region| region.outline.first()) else { continue };
        findings.add(BoardRule::IsolatedCopper, || Finding {
            items: vec![BoardItem::Area(filled.area)],
            at: *corner,
            layer: Some(Layer::Copper(filled.layer)),
            sizes: None,
            text: format!("a piece of {} on {} is connected to nothing", ground.area(filled.area), filled.layer),
        });
    }
}

fn empty(ground: &Ground, filled: &FilledArea) -> Finding {
    let area = ground.state.board.areas.iter().find(|area| area.id == filled.area);
    let reason = if filled.islands.is_empty() { "" } else { ", because nothing connects its copper there" };
    Finding {
        items: vec![BoardItem::Area(filled.area)],
        at: area.and_then(|area| area.outline.first().copied()).unwrap_or_default(),
        layer: Some(Layer::Copper(filled.layer)),
        sizes: None,
        text: format!("{} stays empty on {}{reason}", ground.area(filled.area), filled.layer),
    }
}
