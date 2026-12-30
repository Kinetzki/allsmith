//! Boards as values that can be compared: without ids, and without an order where it means nothing.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{
    Area, BoardOutline, CopperLayer, Layer, LayerDrawing, Length, NamedClass, NetName, Rules, TextPlace, Track, Via,
};
use allsmith_electronics_state::{BoardState, PlacedFootprint};
use serde_json::{Value, json};

use super::footprint_form::{footprint, pieces, place, sorted, standing};

/// Without accepted problems, heights and hidden texts of the board, which KiCad has no place for.
pub fn board(state: &BoardState) -> Value {
    let board = &state.board;
    let edge = if let BoardOutline::Own { shapes } = &board.outline { shapes.as_slice() } else { &[] };
    let edge = edge.iter().map(|shape| LayerDrawing {
        layer: Layer::Edge,
        shape: shape.clone(),
        width: Length::from_um(50),
        filled: false,
    });
    let drawings = board.drawings.iter().flat_map(|item| {
        // Only copper belongs to a net.
        let net = item.net.as_ref().filter(|_| item.drawing.layer.copper().is_some());
        pieces(&item.drawing).into_iter().map(move |drawing| json!({ "drawing": drawing, "net": net }))
    });
    let texts = board.texts.iter().filter(|item| !item.text.place.hidden).map(|item| standing(&item.text));
    // KiCad has no place for the thickness inside when there is no layer inside.
    let copper =
        CopperLayer::stack(board.copper_layers).map(|layer| (layer.to_string(), board.copper_thickness.on(layer)));
    json!({
        "thickness": board.thickness,
        "copper": copper.collect::<BTreeMap<_, _>>(),
        "openings": board.openings,
        "rules": rules(state),
        "edge": sorted(edge.flat_map(|shape| pieces(&shape))),
        "footprints": sorted(state.footprints.iter().map(|placed| placed_footprint(placed))),
        "tracks": sorted(board.tracks.iter().map(|item| track(item))),
        "vias": sorted(board.vias.iter().map(|item| via(item))),
        // KiCad keeps their ids.
        "areas": sorted(board.areas.iter().map(|item| -> &Area { item })),
        "texts": sorted(texts),
        "drawings": sorted(drawings),
    })
}

fn placed_footprint(placed: &PlacedFootprint) -> Value {
    let own = &placed.footprint;
    let place_of = |moved: Option<TextPlace>, usual: TextPlace| place(&moved.unwrap_or(usual));
    json!({
        "reference": placed.reference,
        "value": placed.value,
        "at": placed.at,
        "angle": placed.angle,
        "side": placed.side,
        "is_locked": placed.is_locked,
        "is_fitted": placed.is_fitted,
        "presence": placed.presence,
        "reference_place": place_of(placed.reference_place, own.reference_text.place),
        "value_place": place_of(placed.value_place, own.value_text.place),
        "nets": placed.nets,
        "footprint": footprint(own),
    })
}

/// A net belongs to the first class that lists it. KiCad's classes are read for the nets of the board. It knows no
/// currents and does not ask how warm copper may get.
fn rules(state: &BoardState) -> Value {
    let board = &state.board;
    let on_pads = state.footprints.iter().flat_map(|placed| placed.nets.iter().flatten());
    let on_tracks = board.tracks.iter().filter_map(|track| track.net.as_ref());
    let on_vias = board.vias.iter().filter_map(|via| via.net.as_ref());
    let on_areas = board.areas.iter().filter_map(|area| area.kind.net());
    let on_copper = board.drawings.iter().filter(|item| item.drawing.layer.copper().is_some());
    let on_drawings = on_copper.filter_map(|drawing| drawing.net.as_ref());
    let nets: BTreeSet<&NetName> = on_pads.chain(on_tracks).chain(on_vias).chain(on_areas).chain(on_drawings).collect();
    let Rules { minimum, default, classes, warmer_by: _ } = &board.rules;
    let class = |named: &NamedClass| {
        let first = |net: &NetName| classes.iter().find(|class| class.nets.contains(net)).map(|class| &class.name);
        let own: Vec<_> = nets.iter().filter(|net| first(net) == Some(&named.name)).collect();
        json!({ "name": named.name, "class": named.class, "nets": own })
    };
    json!({ "minimum": minimum, "default": default, "classes": sorted(classes.iter().map(class)) })
}

fn track(track: &Track) -> Value {
    let Track { id: _, net, layer, width, from, to } = track;
    json!({ "net": net, "layer": layer, "width": width, "from": from, "to": to })
}

fn via(via: &Via) -> Value {
    let Via { id: _, net, at, diameter, hole, from, to, rings } = via;
    let ends = [from.min(to), from.max(to)];
    json!({ "net": net, "at": at, "diameter": diameter, "hole": hole, "ends": ends, "rings": rings })
}
