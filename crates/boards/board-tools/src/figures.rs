//! Tells what there is on a board in numbers (A784).

use std::collections::{BTreeMap, BTreeSet};

use allsmith_copper_geometry::{Copper, Hole};
use allsmith_electronics_model::{
    AreaKind, Board, Bounds, CopperLayer, Length, NetName, Point, Region, Side, Size, Via,
};
use allsmith_electronics_state::{BoardState, FootprintOwner, Outline};
use serde::Serialize;
use ts_rs::TS;

use crate::extra::{self, ExtraCosts};

/// Lengths are in millimetres. Whatever lies beside the board does not count.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct BoardFigures {
    /// Of the upright rectangle around it. None as long as its edge is not closed.
    pub size: Option<Size>,
    /// In square millimetres, without what is cut out.
    pub area: Option<f64>,
    pub copper_layers: u8,
    pub components: ComponentFigures,
    pub tracks: TrackFigures,
    pub vias: usize,
    /// The smallest first, and plated ones before others.
    pub holes: Vec<HoleFigures>,
    /// By name.
    pub nets: Vec<NetFigures>,
    pub extra_costs: ExtraCosts,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ComponentFigures {
    pub front: usize,
    pub back: usize,
    /// They still lie beside the board.
    pub without_place: usize,
    /// Footprints that no component of the circuit stands for, such as mounting holes.
    pub loose: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackFigures {
    /// Of straight pieces.
    pub count: usize,
    pub length: Length,
    /// The width of the finest one.
    pub finest: Option<Length>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct HoleFigures {
    /// Width and length. Of a round one both are its diameter.
    pub size: Size,
    pub is_plated: bool,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NetFigures {
    pub net: NetName,
    pub pads: usize,
    /// Of its tracks and of the way through its vias (A785).
    pub length: Length,
    pub vias: usize,
    /// Whether it has copper areas as well. They are not in the length.
    pub has_areas: bool,
}

/// `copper` is that of the board, with whatever areas.
pub fn figures(state: &BoardState, copper: &Copper) -> BoardFigures {
    let board = &*state.board;
    let mut figures = BoardFigures {
        size: size(&state.outline),
        area: None,
        copper_layers: board.copper_layers,
        components: components(state),
        tracks: tracks(board),
        vias: board.vias.len(),
        holes: holes(holes_on(state, copper)),
        nets: nets(state),
        extra_costs: ExtraCosts::default(),
    };
    if let Outline::Closed { edge, cutouts } = &state.outline {
        figures.area = Some(surface(edge) - cutouts.iter().map(|cutout| surface(cutout)).sum::<f64>());
    }
    figures.extra_costs = extra::costs(state, copper, &figures);
    figures
}

/// Of the upright rectangle around a board whose edge is closed.
pub fn size(outline: &Outline) -> Option<Size> {
    let Outline::Closed { edge, .. } = outline else { return None };
    let around = Bounds::of(edge.iter().copied())?;
    Some(Size::new(Length::from_nm(around.width()), Length::from_nm(around.height())))
}

/// Those of components without a place lie beside the board.
pub fn holes_on<'a>(state: &'a BoardState, copper: &'a Copper) -> impl Iterator<Item = &'a Hole> {
    let placed: BTreeSet<_> = state.footprints.iter().filter(|one| one.is_placed).map(|one| one.owner).collect();
    copper.holes().iter().filter(move |hole| hole.item.owner().is_none_or(|owner| placed.contains(&owner)))
}

/// In square millimetres, whichever way the corners run.
fn surface(corners: &[Point]) -> f64 {
    Region { outline: corners.to_vec(), holes: Vec::new() }.area().abs()
}

fn components(state: &BoardState) -> ComponentFigures {
    let mut figures = ComponentFigures::default();
    for placed in &state.footprints {
        let count = match (placed.owner, placed.is_placed, placed.side) {
            (FootprintOwner::Loose(_), ..) => &mut figures.loose,
            (_, false, _) => &mut figures.without_place,
            (_, true, Side::Front) => &mut figures.front,
            (_, true, Side::Back) => &mut figures.back,
        };
        *count += 1;
    }
    figures
}

fn tracks(board: &Board) -> TrackFigures {
    let length = board.tracks.iter().map(|track| track.from.distance(track.to)).sum();
    let finest = board.tracks.iter().map(|track| track.width).min();
    TrackFigures { count: board.tracks.len(), length: rounded(length), finest }
}

fn holes<'h>(holes: impl Iterator<Item = &'h Hole>) -> Vec<HoleFigures> {
    let mut counts: BTreeMap<(Length, Length, bool), usize> = BTreeMap::new();
    for hole in holes {
        let width = Length::from_nm(2 * hole.patch.radius);
        let way = match hole.patch.core[..] {
            [from, .., to] => rounded(from.distance(to)),
            _ => Length::ZERO,
        };
        *counts.entry((width, width + way, !hole.is_plated)).or_default() += 1;
    }
    let figures = counts.into_iter().map(|((width, length, is_bare), count)| HoleFigures {
        size: Size::new(width, length),
        is_plated: !is_bare,
        count,
    });
    figures.collect()
}

fn nets(state: &BoardState) -> Vec<NetFigures> {
    #[derive(Default)]
    struct Net {
        pads: usize,
        length: f64,
        vias: usize,
        has_areas: bool,
    }
    let board = &*state.board;
    let mut nets: BTreeMap<&NetName, Net> = BTreeMap::new();
    let on_board = state.footprints.iter().filter(|placed| placed.is_placed);
    for net in on_board.flat_map(|placed| placed.nets.iter().flatten()) {
        nets.entry(net).or_default().pads += 1;
    }
    for track in &board.tracks {
        if let Some(net) = &track.net {
            nets.entry(net).or_default().length += track.from.distance(track.to);
        }
    }
    for via in &board.vias {
        if let Some(net) = &via.net {
            let figures = nets.entry(net).or_default();
            figures.vias += 1;
            figures.length += depth(via, board);
        }
    }
    for area in &board.areas {
        if let AreaKind::Copper { net: Some(net), .. } = &area.kind {
            nets.entry(net).or_default().has_areas = true;
        }
    }
    let figures = nets.into_iter().map(|(net, Net { pads, length, vias, has_areas })| NetFigures {
        net: net.clone(),
        pads,
        length: rounded(length),
        vias,
        has_areas,
    });
    figures.collect()
}

/// How far a via leads, in nanometres, with the copper layers at equal distances through the board.
fn depth(via: &Via, board: &Board) -> f64 {
    let passed = CopperLayer::stack(board.copper_layers).filter(|layer| via.reaches(*layer)).count();
    let steps = |layers: usize| layers.saturating_sub(1) as f64;
    let whole = steps(usize::from(board.copper_layers));
    if whole > 0.0 { board.thickness.nm() as f64 * steps(passed) / whole } else { 0.0 }
}

fn rounded(nanometres: f64) -> Length {
    Length::from_nm(nanometres.round() as i64)
}
