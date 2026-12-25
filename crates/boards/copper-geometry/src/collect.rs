//! Finds the copper of everything that lies on a board, except filled areas.

use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, Board, Bounds, CopperLayer, Frame, Layer, LayerSet, LayerText, Length, NetName, Pad, PadKind, Patch, Point,
};
use allsmith_electronics_state::{BoardItem, PlacedFootprint, PlacedPad};

use crate::{ClassClearances, Clearance, CopperShape, net_ties::NetTies};

/// Each shape with the point where connections to it are drawn to, if that is not one of its corners.
pub fn shapes_on(
    board: &Board,
    footprints: &[Arc<PlacedFootprint>],
    classes: &ClassClearances,
) -> Vec<(CopperShape, Option<Point>)> {
    let mut shapes: Vec<(CopperShape, Option<Point>)> = Vec::new();
    let mut drawn = Vec::new();
    for footprint in footprints {
        let ties = NetTies::of(footprint);
        let first = shapes.len();
        shapes.extend(pads(footprint, board.copper_layers, classes));
        ties.mark_pads(shapes[first..].iter_mut().map(|(shape, _)| shape));
        drawn.extend(graphics(footprint).map(|shape| (ties.marked(shape, &shapes[first..]), None)));
    }
    let on_board = tracks(board).chain(vias(board)).chain(drawings(board));
    let with_nets = on_board.map(|shape| CopperShape { clearance: classes.of(shape.net.as_ref()), ..shape });
    shapes.extend(drawn);
    shapes.extend(with_nets.chain(texts(board)).map(|shape| (shape, None)));
    shapes
}

/// None when nothing is drawn, as by a pen without width.
fn shape(item: BoardItem, net: Option<NetName>, layers: LayerSet, patches: Vec<Patch>) -> Option<CopperShape> {
    let bounds = Bounds::around(&patches)?;
    let (text_box, clearance, tied) = (None, Clearance::default(), Vec::new());
    Some(CopperShape { item, net, layers, patches, text_box, bounds, clearance, tied })
}

fn written(item: BoardItem, text: &LayerText, reference: &str, value: &str) -> Option<CopperShape> {
    let shape = shape(item, None, only(text.layer.copper()?), text.patches(reference, value))?;
    Some(CopperShape { text_box: box_around(&shape.patches, text.place.angle), ..shape })
}

fn box_around(patches: &[Patch], angle: Angle) -> Option<[Point; 4]> {
    let upright = Frame::new(Point::ORIGIN, -angle);
    let Bounds { min, max } = patches.iter().filter_map(|patch| patch.placed(&upright).bounds()).reduce(Bounds::and)?;
    let turned = Frame::new(Point::ORIGIN, angle);
    let corners = [min, Point { x: max.x, ..min }, max, Point { x: min.x, ..max }];
    Some(corners.map(|corner| turned.point(corner)))
}

fn pads(
    footprint: &PlacedFootprint,
    count: u8,
    classes: &ClassClearances,
) -> impl Iterator<Item = (CopperShape, Option<Point>)> {
    footprint.pads().filter(|placed| !placed.pad.is_only_a_hole()).flat_map(move |placed| {
        let middle = middle(footprint, placed.pad);
        let clearance = pad_clearance(&placed, classes);
        joined_layers(&placed, count).into_iter().filter_map(move |layers| {
            let shape = shape(placed.item, placed.net.cloned(), layers, placed.copper.clone())?;
            Some((CopperShape { clearance, ..shape }, Some(middle)))
        })
    })
}

pub fn pad_clearance(placed: &PlacedPad, classes: &ClassClearances) -> Clearance {
    let own = placed.pad.rules.clearance.map(Length::nm).filter(|clearance| *clearance > 0);
    Clearance { own, ..classes.of(placed.net) }
}

/// Only the wall of a plated hole leads from one layer to another.
fn joined_layers(placed: &PlacedPad, count: u8) -> Vec<LayerSet> {
    let layers = placed.layers.copper(count);
    if placed.pad.kind == PadKind::Through {
        let all: LayerSet = layers.map(Layer::Copper).collect();
        return if all.is_empty() { Vec::new() } else { vec![all] };
    }
    layers.map(only).collect()
}

fn only(layer: CopperLayer) -> LayerSet {
    LayerSet::from_iter([Layer::Copper(layer)])
}

fn middle(footprint: &PlacedFootprint, pad: &Pad) -> Point {
    footprint.frame().then(&Frame::new(pad.at, pad.angle)).point(pad.offset)
}

fn graphics(footprint: &PlacedFootprint) -> impl Iterator<Item = CopperShape> {
    let own = &footprint.footprint;
    // Working out every stroke of the print costs more than all other copper together.
    let is_drawn = own.drawings.iter().any(|drawing| drawing.layer.copper().is_some());
    let drawings = is_drawn.then(|| footprint.drawings()).into_iter().flatten();
    let item = BoardItem::Footprint(footprint.owner);
    let drawings = drawings.filter_map(move |(layer, patches)| shape(item, None, only(layer.copper()?), patches));
    let texts = footprint.written();
    drawings.chain(texts.filter_map(move |(_, text)| written(item, &text, &footprint.reference, &footprint.value)))
}

fn tracks(board: &Board) -> impl Iterator<Item = CopperShape> {
    board.tracks.iter().filter_map(|track| {
        let line = Patch::line(track.from, track.to, track.width.nm());
        shape(BoardItem::Track(track.id), track.net.clone(), only(track.layer), vec![line])
    })
}

fn vias(board: &Board) -> impl Iterator<Item = CopperShape> {
    board.vias.iter().filter_map(|via| {
        let reached = CopperLayer::stack(board.copper_layers).filter(|layer| via.reaches(*layer));
        let disc = Patch::disc(via.at, via.diameter.nm() / 2);
        shape(BoardItem::Via(via.id), via.net.clone(), reached.map(Layer::Copper).collect(), vec![disc])
    })
}

fn drawings(board: &Board) -> impl Iterator<Item = CopperShape> {
    board.drawings.iter().filter_map(|drawn| {
        let layer = drawn.drawing.layer.copper()?;
        shape(BoardItem::Drawing(drawn.id), drawn.net.clone(), only(layer), drawn.drawing.patches())
    })
}

fn texts(board: &Board) -> impl Iterator<Item = CopperShape> {
    board.texts.iter().filter_map(|text| written(BoardItem::Text(text.id), &text.text, "", ""))
}
