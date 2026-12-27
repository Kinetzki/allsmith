//! What items look like, in short. An accepted problem counts again when one of them moves or changes (A132).
//!
//! This goes into project files as a checksum, so the same look has to give the same text in every version of
//! allsmith.

use std::collections::{HashMap, HashSet};

use allsmith_electronics_model::{
    Area, AreaKind, Component, ComponentId, Forbidden, Layer, LayerSet, LayerText, NetName, Patch, Pin, Point,
    TextPlace, Track, Via, ViaRings,
};
use allsmith_electronics_state::{BoardItem, BoardState, CircuitState, PageItem, PlacedFootprint, PlacedPad};

/// Those of the wanted items that lie on the board.
pub fn on_board(state: &BoardState, wanted: &HashSet<BoardItem>) -> HashMap<BoardItem, String> {
    let board = &state.board;
    let mut looks = HashMap::new();
    let mut add = |item: BoardItem, look: &dyn Fn() -> String| {
        if wanted.contains(&item) {
            looks.insert(item, look());
        }
    };
    board.tracks.iter().for_each(|track| add(BoardItem::Track(track.id), &|| of_track(track)));
    board.vias.iter().for_each(|via| add(BoardItem::Via(via.id), &|| of_via(via)));
    board.areas.iter().for_each(|area| add(BoardItem::Area(area.id), &|| of_area(area)));
    board.texts.iter().for_each(|text| add(BoardItem::Text(text.id), &|| of_text(&text.text)));
    for drawn in &board.drawings {
        let look = || format!("{} {} {}", drawn.drawing.layer, patches(&drawn.drawing.patches()), net(&drawn.net));
        add(BoardItem::Drawing(drawn.id), &look);
    }
    for footprint in &state.footprints {
        add(BoardItem::Footprint(footprint.owner), &|| of_footprint(footprint));
        for index in 0..footprint.footprint.pads.len() {
            let item = BoardItem::Pad { owner: footprint.owner, index };
            add(item, &|| footprint.pad(index).map(|pad| of_pad(&pad)).unwrap_or_default());
        }
    }
    looks
}

/// Those of the wanted items that stand on a page.
pub fn on_pages(state: &CircuitState, wanted: &HashSet<PageItem>) -> HashMap<PageItem, String> {
    let mut looks = HashMap::new();
    let mut add = |item: PageItem, look: String| {
        if wanted.contains(&item) {
            looks.insert(item, look);
        }
    };
    let owners: HashSet<_> = wanted.iter().filter_map(owner).collect();
    for component in state.circuit.components.iter().filter(|component| owners.contains(&component.id)) {
        for place in &component.units {
            let item = PageItem::Unit { component: component.id, unit: place.unit };
            add(item, format!("{} {}{}", component.symbol, of_unit(component, place.unit), of_old_model(component)));
        }
        let units = state.symbol_of(component).into_iter().flat_map(|symbol| symbol.units.iter().zip(1..));
        for (pin, unit) in units.flat_map(|(own, unit)| own.pins.iter().map(move |pin| (pin, unit))) {
            let item = PageItem::Pin { component: component.id, number: pin.number.clone() };
            let name = state.netlist.net_at(component.id, &pin.number).map(|net| net.name.clone());
            add(item, format!("{} {} {}", of_unit(component, unit), of_pin(pin), net(&name)));
        }
    }
    for page in &state.circuit.pages {
        for supply in &page.supplies {
            let place = format!("{} {:?} {}", point(supply.at), supply.turn, supply.mirrored);
            add(PageItem::Supply(supply.id), format!("{} {place} {} {}", page.id, supply.symbol, supply.net));
        }
        for wire in &page.wires {
            add(PageItem::Wire(wire.id), format!("{} {} {}", page.id, point(wire.from), point(wire.to)));
        }
        for label in &page.labels {
            let look = format!("{} {} {:?} {}", page.id, point(label.at), label.turn, label.net);
            add(PageItem::Label(label.id), look);
        }
        for text in &page.texts {
            add(PageItem::Text(text.id), format!("{} {} {}", page.id, of_place(&text.place), text.text));
        }
    }
    looks
}

fn owner(item: &PageItem) -> Option<ComponentId> {
    match item {
        PageItem::Unit { component, .. } | PageItem::Caption { component, .. } | PageItem::Pin { component, .. } => {
            Some(*component)
        }
        PageItem::Supply(_) | PageItem::Wire(_) | PageItem::Label(_) | PageItem::Text(_) => None,
    }
}

fn of_track(track: &Track) -> String {
    let (from, to) = (point(track.from), point(track.to));
    format!("{} {} {from} {to} {}", track.layer, track.width.nm(), net(&track.net))
}

fn of_via(via: &Via) -> String {
    let sizes = format!("{} {}", via.diameter.nm(), via.hole.nm());
    let rings = match via.rings {
        ViaRings::All => "",
        ViaRings::Joined => " joined",
        ViaRings::JoinedAndEnds => " joined and ends",
    };
    format!("{} {sizes} {} {} {}{rings}", point(via.at), via.from, via.to, net(&via.net))
}

fn of_area(area: &Area) -> String {
    let cutouts: Vec<_> = area.cutouts.iter().map(|cutout| points(cutout)).collect();
    let kind = match &area.kind {
        AreaKind::Copper { net: name, priority, fill } => {
            let lengths = [fill.clearance, fill.min_width, fill.spoke_gap, fill.spoke_width].map(|length| length.nm());
            format!("copper {} {priority} {lengths:?} {:?} {:?}", net(name), fill.pads, fill.islands)
        }
        AreaKind::Keepout { forbids } => {
            let Forbidden { tracks, vias, pads, areas, components } = forbids;
            format!("keepout {:?}", [tracks, vias, pads, areas, components])
        }
    };
    format!("{} {} {} {kind}", layers(area.layers), points(&area.outline), cutouts.join("|"))
}

fn of_text(written: &LayerText) -> String {
    format!("{} {} {}", written.layer, of_place(&written.place), written.text)
}

/// Its place and whatever the checks look at.
fn of_footprint(placed: &PlacedFootprint) -> String {
    let place = format!("{} {} {} {:?}", placed.is_placed, point(placed.at), placed.angle.degrees(), placed.side);
    let own = &placed.footprint;
    let pads = own.pads.iter().map(|pad| {
        let hole = pad.hole_patch().as_ref().map(patch).unwrap_or_default();
        format!("{} {} {hole}", layers(pad.layers), patches(&pad.patches()))
    });
    let courtyards = own.drawings.iter().filter(|drawing| matches!(drawing.layer, Layer::Courtyard(_)));
    let courtyards = courtyards.map(|drawing| format!("{} {}", drawing.layer, patches(&drawing.patches())));
    [place].into_iter().chain(pads).chain(courtyards).collect::<Vec<_>>().join("/")
}

fn of_pad(pad: &PlacedPad) -> String {
    let hole = pad.hole.as_ref().map(patch).unwrap_or_default();
    format!("{} {} {hole} {}", layers(pad.layers), patches(&pad.copper), net(&pad.net.cloned()))
}

/// Empty for a unit that stands on no page.
fn of_unit(component: &Component, unit: u16) -> String {
    let place = component.units.iter().find(|place| place.unit == unit);
    place.map(|at| format!("{} {} {:?} {}", at.page, point(at.at), at.turn, at.mirrored)).unwrap_or_default()
}

/// Nothing as long as its simulation model belongs to its value, so that files from before stay as they are (A456).
fn of_old_model(component: &Component) -> String {
    let old = component.simulation_model().zip(component.value_of_model());
    old.map(|(model, first)| format!(" {model} {first}|{}", component.value)).unwrap_or_default()
}

fn of_pin(pin: &Pin) -> String {
    format!("{} {:?}", point(pin.at), pin.kind)
}

fn of_place(place: &TextPlace) -> String {
    let style = &place.style;
    let sizes = [style.size.width, style.size.height, style.pen].map(|length| length.nm());
    let place = format!("{} {} {}", point(place.at), place.angle.degrees(), place.hidden);
    format!("{place} {sizes:?} {} {:?} {:?}", style.italic, style.horizontal, style.vertical)
}

fn net(name: &Option<NetName>) -> &str {
    name.as_ref().map_or("", NetName::as_str)
}

fn layers(layers: LayerSet) -> String {
    layers.iter().map(|layer| layer.to_string()).collect::<Vec<_>>().join(",")
}

fn patches(patches: &[Patch]) -> String {
    patches.iter().map(patch).collect::<Vec<_>>().join("|")
}

fn patch(patch: &Patch) -> String {
    format!("{}:{}", patch.radius, points(&patch.core))
}

fn points(points: &[Point]) -> String {
    points.iter().copied().map(point).collect::<Vec<_>>().join(";")
}

fn point(point: Point) -> String {
    format!("{},{}", point.x, point.y)
}

#[cfg(test)]
mod tests;
