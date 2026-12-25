//! Widths, diameters and holes that are smaller than the board allows.

use allsmith_copper_geometry::distance;
use allsmith_electronics_model::{
    Footprint, Layer, LayerSet, Length, Minimums, NetName, Pad, PadKind, Patch, Point, Track, Via,
};
use allsmith_electronics_state::{BoardItem, BoardRule, PlacedFootprint, Sizes};

use crate::{
    findings::{Finding, Findings},
    ground::{Ground, TOLERANCE},
    lines::lines,
    names::mm,
};

pub struct TooSmall<'a> {
    pub rule: BoardRule,
    item: BoardItem,
    net: Option<&'a NetName>,
    at: Point,
    layer: Option<Layer>,
    sizes: Sizes,
}

pub fn check(ground: &Ground, findings: &mut Findings) {
    let (board, minimum) = (&ground.state.board, ground.minimum());
    let of_tracks = board.tracks.iter().filter_map(|track| of_track(minimum, track));
    let of_vias = board.vias.iter().flat_map(|via| of_via(minimum, via));
    let placed = ground.state.footprints.iter().filter(|footprint| footprint.is_placed);
    let of_pads = placed.flat_map(|footprint| of_pads(minimum, footprint));
    for small in of_tracks.chain(of_vias).chain(of_pads) {
        findings.add(small.rule, || small.finding(ground));
    }
}

pub fn of_track<'a>(minimum: &Minimums, track: &'a Track) -> Option<TooSmall<'a>> {
    Some(TooSmall {
        rule: BoardRule::TrackWidth,
        item: BoardItem::Track(track.id),
        net: track.net.as_ref(),
        at: Point::nm((track.from.x + track.to.x) / 2, (track.from.y + track.to.y) / 2),
        layer: Some(Layer::Copper(track.layer)),
        sizes: too_small(track.width, minimum.track_width)?,
    })
}

pub fn of_via<'a>(minimum: &Minimums, via: &'a Via) -> impl Iterator<Item = TooSmall<'a>> + use<'a> {
    let ring = Length::from_nm(((via.diameter - via.hole).nm() / 2).max(0));
    let sizes = [
        (BoardRule::ViaDiameter, via.diameter, minimum.via_diameter),
        (BoardRule::AnnularWidth, ring, minimum.ring),
        (BoardRule::DrillOutOfRange, via.hole, minimum.hole),
    ];
    sizes.into_iter().filter_map(move |(rule, measured, needed)| {
        let (item, net) = (BoardItem::Via(via.id), via.net.as_ref());
        Some(TooSmall { rule, item, net, at: via.at, layer: None, sizes: too_small(measured, needed)? })
    })
}

fn of_pads<'a>(minimum: &'a Minimums, placed: &'a PlacedFootprint) -> impl Iterator<Item = TooSmall<'a>> {
    placed.footprint.pads.iter().enumerate().flat_map(move |(index, pad)| {
        let ring = ring(&placed.footprint, pad, minimum.ring).and_then(|ring| too_small(ring, minimum.ring));
        let hole = pad.hole.and_then(|hole| too_small(hole.smaller(), minimum.hole));
        let found = [(BoardRule::AnnularWidth, ring), (BoardRule::DrillOutOfRange, hole)];
        found.into_iter().filter_map(move |(rule, sizes)| {
            let item = BoardItem::Pad { owner: placed.owner, index };
            let net = placed.nets.get(index).and_then(Option::as_ref);
            Some(TooSmall { rule, item, net, at: placed.frame().point(pad.at), layer: None, sizes: sizes? })
        })
    })
}

fn too_small(measured: Length, needed: Length) -> Option<Sizes> {
    ((needed - measured).nm() > TOLERANCE).then_some(Sizes { measured, needed })
}

/// The least copper around a plated hole. As in KiCad, pads with the same number help each other.
fn ring(footprint: &Footprint, pad: &Pad, needed: Length) -> Option<Length> {
    let hole = pad.hole_patch().filter(|_| pad.kind == PadKind::Through)?;
    let around = |patch: Patch| {
        let depths = hole.core.iter().map(|end| depth(&patch, *end));
        depths.fold(f64::INFINITY, f64::min) - hole.radius as f64
    };
    let widest = |pad: &Pad| pad.patches().into_iter().map(around).fold(0.0, f64::max).round() as i64;
    let own = widest(pad);
    if own >= needed.nm() || pad.number.is_empty() {
        return Some(Length::from_nm(own));
    }
    let same =
        footprint.pads.iter().filter(|other| other.number == pad.number && shares_copper(other.layers, pad.layers));
    same.map(widest).max().map(Length::from_nm)
}

fn shares_copper(a: LayerSet, b: LayerSet) -> bool {
    a.iter().any(|layer| layer.copper().is_some() && b.contains(layer))
}

/// How far the point lies from the border of the patch. Below zero when it lies outside.
fn depth(patch: &Patch, point: Point) -> f64 {
    let dot = Patch::disc(point, 0);
    let to_core = distance(&Patch { core: patch.core.clone(), radius: 0 }, &dot);
    if to_core > 0.0 || patch.core.len() < 3 {
        return patch.radius as f64 - to_core;
    }
    let to_sides = lines(&patch.core).map(|[from, to]| distance(&Patch::line(from, to, 0), &dot));
    patch.radius as f64 + to_sides.fold(f64::INFINITY, f64::min)
}

impl TooSmall<'_> {
    pub fn finding(&self, ground: &Ground) -> Finding {
        let (measured, needed) = (mm(self.sizes.measured), mm(self.sizes.needed));
        let name = ground.name(self.item, self.net);
        let what = match self.rule {
            BoardRule::ViaDiameter => format!("{name} has a diameter of {measured}"),
            BoardRule::AnnularWidth => format!("{name} has {measured} of copper around its hole"),
            BoardRule::DrillOutOfRange => format!("{} is {measured} wide", ground.name_of_hole(self.item, self.net)),
            _ => format!("{name} is {measured} wide"),
        };
        Finding {
            items: vec![self.item],
            at: self.at,
            layer: self.layer,
            sizes: Some(self.sizes),
            text: format!("{what}, but at least {needed} are needed"),
        }
    }
}
