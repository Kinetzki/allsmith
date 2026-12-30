//! Draws boards.

mod areas;
mod hatching;
mod holes;
mod keepouts;
mod layers;
mod openings;
mod order;
mod outside;
mod pad_numbers;
mod preview;

use std::{collections::BTreeMap, fmt::Display, iter, ops::Range, sync::Arc};

use allsmith_electronics_model::{
    CopperLayer, Layer, LayerDrawing, Length, Openings, Patch, Point, REFERENCE, Shape, VALUE, Via,
};
use allsmith_electronics_state::{BoardItem, BoardState, OpenConnection, Outline, PlacedFootprint};
use allsmith_flat_scene::{FlatScene, Pen, Piece};

use crate::{BoardView, colors, extent, parallel, surface::cover};
use holes::Holes;
use layers::{Kind, Layers};
use order::Level;

pub use outside::{OuterSide, of as outside};
pub use preview::draw as draw_footprint;

/// KiCad's width for the edge of a board.
const EDGE_WIDTH: Length = Length::from_um(50);
/// Half of it is less than a nanometre, and what has no width is drawn as thin as the screen allows.
const HAIRLINE: Length = Length::from_nm(1);
/// Half the cross that marks an open connection between two layers at the same place.
const CROSS_SIZE: i64 = 200_000;
/// Footprints with more pads are drawn in several parts at the same time.
const PADS_AT_ONCE: usize = 500;

/// Draws some pieces of the board, and tells where they lie.
type Job<'a> = Box<dyn FnOnce() -> Vec<(Level, Arc<Piece>)> + Send + 'a>;

pub fn draw(state: &BoardState, view: &BoardView) -> FlatScene {
    draw_named(state, view, Vec::new(), Some)
}

/// What `further` jobs draw lies on top of its level. `name` tells what an item is called in the picture. One without a
/// name cannot be pointed at.
fn draw_named<N: Display>(
    state: &BoardState,
    view: &BoardView,
    further: Vec<Job>,
    name: impl Fn(BoardItem) -> Option<N> + Sync,
) -> FlatScene {
    let layers = lay_out(state, view);
    let copper: Vec<CopperLayer> = layers.copper().collect();
    // Areas take longest, so they are begun first.
    let mut jobs = areas::fill(&state.areas, &layers);
    jobs.push(Box::new(|| drill(state, &copper, &name)));
    jobs.extend(layers.draw(&name));
    jobs.extend(further);
    let mut levels: BTreeMap<Level, Vec<Arc<Piece>>> = BTreeMap::new();
    for (level, piece) in parallel::map(jobs, |job| job()).into_iter().flatten() {
        levels.entry(level).or_default().push(piece);
    }
    let from_below = order::from_below(view.top).into_iter();
    let mut pieces: Vec<_> = from_below.filter_map(|level| levels.remove(&level)).flatten().collect();
    if view.open_connections {
        pieces.extend(draw_open(&state.open_connections));
    }
    let edge: &[Point] = match &state.outline {
        Outline::Missing { .. } => &[],
        Outline::Closed { edge, .. } => edge,
    };
    FlatScene { background: colors::BOARD, view: extent::of(edge, &pieces), pieces }
}

/// Everything but holes, open connections and the copper of areas.
fn lay_out(state: &BoardState, view: &BoardView) -> Layers {
    let board = &*state.board;
    let mut layers = Layers::new(view.layers, board.copper_layers);
    areas::put_outlines(&mut layers, &board.areas);
    keepouts::put(&mut layers, state);
    layers.put(Layer::Edge, Kind::Outline, None, edge(&state.outline));
    for drawing in &board.drawings {
        let item = Some(BoardItem::Drawing(drawing.id));
        layers.put(drawing.drawing.layer, Kind::Drawings, item, visible(&drawing.drawing));
    }
    for text in &board.texts {
        // What stands for a reference or a value means nothing outside a footprint, so it stays as it is written.
        let item = Some(BoardItem::Text(text.id));
        layers.put(text.text.layer, Kind::Texts, item, text.text.patches(REFERENCE, VALUE));
    }
    for track in &board.tracks {
        let item = Some(BoardItem::Track(track.id));
        let line = Patch::line(track.from, track.to, track.width.nm());
        layers.put(Layer::Copper(track.layer), Kind::Tracks, item, vec![line]);
    }
    let footprints = state.footprints.iter().flat_map(|footprint| parts(footprint).map(move |pads| (footprint, pads)));
    let put = |(footprint, pads): (&Arc<_>, _)| put_footprint(layers.blank(), footprint, pads, &board.openings);
    parallel::map(footprints.collect(), put).into_iter().for_each(|part| layers.add(part));
    for via in &board.vias {
        put_via(&mut layers, state, via);
    }
    layers
}

fn edge(outline: &Outline) -> Vec<Patch> {
    match outline {
        Outline::Missing { .. } => Vec::new(),
        Outline::Closed { edge, cutouts } => along(iter::once(edge).chain(cutouts), EDGE_WIDTH),
    }
}

/// Lines along closed rings.
fn along<'a>(rings: impl IntoIterator<Item = &'a Vec<Point>>, width: Length) -> Vec<Patch> {
    rings.into_iter().flat_map(|ring| Shape::Polygon { points: ring.clone() }.patches(width, false)).collect()
}

/// Lines without a width are drawn as thin as the screen allows, as in KiCad.
fn visible(drawing: &LayerDrawing) -> Vec<Patch> {
    let is_thin = drawing.width == Length::ZERO && !drawing.filled;
    let width = if is_thin { HAIRLINE } else { drawing.width };
    drawing.shape.patches(width, drawing.filled)
}

/// The pads of a footprint by their indices. There is a first part even without any pads.
fn parts(footprint: &PlacedFootprint) -> impl Iterator<Item = Range<usize>> + use<> {
    let count = footprint.footprint.pads.len();
    (0..count.max(1)).step_by(PADS_AT_ONCE).map(move |first| first..count.min(first + PADS_AT_ONCE))
}

/// Puts some of its pads on the layers, and all else together with the first ones.
fn put_footprint(mut layers: Layers, footprint: &PlacedFootprint, pads: Range<usize>, openings: &Openings) -> Layers {
    if pads.start == 0 {
        let item = Some(BoardItem::Footprint(footprint.owner));
        let frame = footprint.frame();
        for drawing in &footprint.footprint.drawings {
            let placed = visible(drawing).iter().map(|patch| patch.placed(&frame)).collect();
            layers.put(footprint.layer(drawing.layer), Kind::Drawings, item, placed);
        }
        for (item, text) in footprint.written() {
            layers.put(text.layer, Kind::Texts, Some(item), text.patches(&footprint.reference, &footprint.value));
        }
    }
    for pad in pads.filter_map(|index| footprint.pad(index)) {
        let is_only_a_hole = pad.pad.is_only_a_hole();
        for layer in pad.layers.iter() {
            let surface = match layer {
                _ if !layers.shows(layer) => continue,
                Layer::Copper(_) if is_only_a_hole => continue,
                Layer::Mask(_) | Layer::Paste(_) => openings::of_pad(&pad, layer, openings),
                _ => pad.copper.clone(),
            };
            layers.put(layer, Kind::Pads, Some(pad.item), surface);
        }
    }
    layers
}

fn put_via(layers: &mut Layers, state: &BoardState, via: &Via) {
    let item = Some(BoardItem::Via(via.id));
    for layer in layers.copper().filter(|layer| via.reaches(*layer)) {
        // Something is drawn beneath the hole too, where a click has to find the via.
        let width = if state.has_ring(via, layer) { via.diameter } else { via.hole };
        layers.put(Layer::Copper(layer), Kind::Vias, item, vec![Patch::disc(via.at, width.nm() / 2)]);
    }
    for (layer, opening) in openings::of_via(via, &state.board.openings) {
        layers.put(layer, Kind::Vias, item, vec![opening]);
    }
}

/// Holes are shown together with any copper: those of pads always, those of vias when they reach it.
fn drill<N: Display>(
    state: &BoardState,
    shown: &[CopperLayer],
    name: impl Fn(BoardItem) -> Option<N>,
) -> Vec<(Level, Arc<Piece>)> {
    let mut holes = Holes::default();
    if !shown.is_empty() {
        for pad in state.footprints.iter().flat_map(|footprint| footprint.pads()) {
            holes.drill_pad(&pad, name(pad.item));
        }
    }
    for via in state.board.vias.iter().filter(|via| shown.iter().any(|layer| via.reaches(*layer))) {
        holes.drill_via(via, name(BoardItem::Via(via.id)));
    }
    holes.finish().into_iter().map(|piece| (Level::Holes, piece)).collect()
}

/// Each bears the name of its net, so that it can light up together with it. It is no item of the board.
fn draw_open(connections: &[OpenConnection]) -> Option<Arc<Piece>> {
    let mut pen = Pen::new("open connections", colors::OPEN_CONNECTION);
    for connection in connections {
        pen.item(format!("open:{}", connection.net));
        let (from, to) = (connection.from, connection.to);
        if from == to {
            let (rising, falling) = (Point::nm(CROSS_SIZE, CROSS_SIZE), Point::nm(CROSS_SIZE, -CROSS_SIZE));
            cover(&mut pen, &[rising, falling].map(|corner| Patch::line(from - corner, from + corner, 0)));
        } else {
            cover(&mut pen, &[Patch::line(from, to, 0)]);
        }
    }
    pen.finish()
}
