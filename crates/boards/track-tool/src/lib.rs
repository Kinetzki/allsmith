//! Leads a track to the pointer. Nothing here performs I/O.

mod ends;
mod path;

use std::sync::Arc;

use allsmith_board_checker::check_new;
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{
    CopperLayer, Layer, LayerSet, Length, NetClass, NetName, Point, Track, TrackId, Via, ViaId, ViaRings,
};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardState};
use serde::Deserialize;
use ts_rs::TS;

use crate::ends::{Ends, Place};
pub use crate::path::Bend;

/// What the user points at while drawing a track.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TrackRequest {
    /// Where the track begins, exactly as `LaidTrack` gave it. None while the user still looks for a place.
    #[serde(default)]
    pub start: Option<Point>,
    pub pointer: Point,
    pub layer: CopperLayer,
    /// A track can also begin at something on these layers when there is nothing on `layer`.
    #[serde(default)]
    pub shown: LayerSet,
    /// From the pointer on, the track is to go on here.
    #[serde(default)]
    pub next_layer: Option<CopperLayer>,
    /// Instead of the width in its net class.
    #[serde(default)]
    pub width: Option<Length>,
    #[serde(default)]
    pub bend: Bend,
    /// Ends without anything to end at lie on it. Zero when they may lie anywhere.
    pub grid: Length,
    /// What is this near to the pointer counts as lying under it.
    pub reach: Length,
}

/// What a click would lay. The board has none of it yet.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidTrack {
    pub start: End,
    pub end: End,
    pub layer: CopperLayer,
    pub net: Option<NetName>,
    /// At most two, from the start to the end.
    pub tracks: Vec<Arc<Track>>,
    pub via: Option<Arc<Via>>,
    /// Of each piece that must not lie there, the first one. Its first item is the piece (D43).
    pub problems: Vec<BoardProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    pub at: Point,
    /// The pad, via or track that lies there.
    pub item: Option<BoardItem>,
}

/// Looks for no way around anything (D44).
pub fn lay(state: &BoardState, copper: &Copper, request: &TrackRequest) -> LaidTrack {
    let ends = Ends { state, copper, grid: request.grid, reach: request.reach };
    let Some(start) = request.start else {
        let (layer, place) = ends.begin(request.pointer, request.layer, request.shown);
        let end = place.end();
        return LaidTrack { start: end, end, layer, net: place.net, tracks: vec![], via: None, problems: vec![] };
    };
    let layer = request.layer;
    let start = ends.start(start, layer);
    let end = ends.end(request.pointer, layer, start.net.as_ref());
    let net = start.net.clone().or_else(|| end.net.clone());
    let class = state.board.rules.class_of(net.as_ref());
    let width = request.width.unwrap_or(class.track_width);
    let track = |[from, to]: [Point; 2]| Track { id: TrackId::new(), net: net.clone(), layer, width, from, to };
    let tracks: Vec<_> = path::lines(start.at, end.at, request.bend).map(|line| Arc::new(track(line))).collect();
    let via = request.next_layer.filter(|next| *next != layer && !end.layers.contains(Layer::Copper(*next)));
    let via = via.map(|_| Arc::new(through(&end, net.clone(), class)));
    let problems = check_new(state, copper, &tracks, via.as_slice());
    LaidTrack { start: start.end(), end: end.end(), layer, net, tracks, via, problems }
}

fn through(place: &Place, net: Option<NetName>, class: &NetClass) -> Via {
    let (from, to) = (CopperLayer::FRONT, CopperLayer::BACK);
    let (diameter, hole) = (class.via_diameter, class.via_hole);
    Via { id: ViaId::new(), net, at: place.at, diameter, hole, from, to, rings: ViaRings::All }
}
