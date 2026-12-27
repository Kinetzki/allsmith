//! Circuits as values that can be compared: without ids, and without an order where it means nothing.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    Component, ComponentId, ComponentSimulation, Footprint, FootprintId, Length, Page, PageId, Point, Size, Symbol,
    TextPlace, TextStyle, UnitPlace,
};
use allsmith_electronics_state::CircuitState;
use serde_json::{Value, json};

use super::footprint_form::sorted;

/// KiCad's schematics count in these.
const STEP: i64 = 100;

/// Without accepted problems and hidden texts on pages, which KiCad has no place for.
pub fn circuit(state: &CircuitState, footprints: &[Arc<Footprint>]) -> Value {
    let circuit = &state.circuit;
    let references: BTreeMap<ComponentId, &str> =
        circuit.components.iter().map(|component| (component.id, &*component.reference)).collect();
    let nets = state.netlist.nets().iter().map(|net| {
        let pins = net.pins.iter().map(|pin| (references[&pin.component], &pin.number));
        json!({ "name": net.name, "is_named": net.is_named, "pins": sorted(pins) })
    });
    json!({
        "pages": circuit.pages.iter().map(|item| page(item, state)).collect::<Vec<_>>(),
        "components": sorted(circuit.components.iter().map(|item| component(item, state, footprints))),
        "nets": sorted(nets),
        "symbols": sorted(state.symbols.values().map(|item| symbol(item))),
    })
}

/// All of it but its id, which is that of our document.
pub fn symbol(symbol: &Symbol) -> Value {
    let mut value = json!(symbol);
    value.as_object_mut().expect("a symbol has named parts").remove("id");
    value
}

fn page(page: &Page, state: &CircuitState) -> Value {
    let wires = page.wires.iter().map(|wire| {
        let ends = [rounded(wire.from), rounded(wire.to)];
        [ends[0].min(ends[1]), ends[0].max(ends[1])]
    });
    let labels = page.labels.iter().map(|label| json!([label.net, rounded(label.at), label.turn]));
    let supplies = page.supplies.iter().map(|supply| {
        let symbol = &state.symbols[&supply.symbol].name;
        json!([symbol, supply.net, rounded(supply.at), supply.turn, supply.mirrored])
    });
    let texts = page.texts.iter().filter(|text| !text.place.hidden);
    let texts = texts.map(|text| json!([text.text, place(&text.place.upright())]));
    json!({
        "name": page.name,
        "size": page.size,
        "wires": sorted(wires),
        "labels": sorted(labels),
        "supplies": sorted(supplies),
        "texts": sorted(texts),
    })
}

fn component(component: &Component, state: &CircuitState, footprints: &[Arc<Footprint>]) -> Value {
    let symbol = &state.symbols[&component.symbol];
    let page = |id: PageId| state.circuit.pages.iter().position(|page| page.id == id);
    let unit = |unit: &UnitPlace| {
        json!({
            "unit": unit.unit,
            "page": page(unit.page),
            "at": rounded(unit.at),
            "turn": unit.turn,
            "mirrored": unit.mirrored,
            "reference_text": place(&unit.reference_text.unwrap_or(symbol.reference_text)),
            "value_text": place(&unit.value_text.unwrap_or(symbol.value_text)),
        })
    };
    let footprint = |id: FootprintId| &footprints.iter().find(|item| item.id == id).expect("the project has it").name;
    json!({
        "reference": component.reference,
        "value": component.value,
        "symbol": symbol.name,
        "footprint": component.footprint.map(footprint),
        "units": sorted(component.units.iter().map(unit)),
        "pins": component.pins,
        "fitted": component.fitted,
        "presence": component.presence,
        "fields": component.fields,
        "simulation": component.simulation.as_ref().map(|item| simulation(item, state)),
    })
}

fn simulation(simulation: &ComponentSimulation, state: &CircuitState) -> Value {
    let ComponentSimulation::Model { model, copies, .. } = simulation else { return json!("left out") };
    let model = &state.simulation_models[model];
    json!({ "model": model.name, "behavior": model.behavior, "copies": copies })
}

fn rounded(point: Point) -> Point {
    Point::nm(nearest(point.x), nearest(point.y))
}

fn nearest(nm: i64) -> i64 {
    (nm as f64 / STEP as f64).round() as i64 * STEP
}

/// With a pen that KiCad has.
fn place(place: &TextPlace) -> TextPlace {
    let length = |length: Length| Length::from_nm(nearest(length.nm()));
    let size = Size::new(length(place.style.size.width), length(place.style.size.height));
    let widest = Length::from_nm(size.smaller().nm() / 4);
    let thinnest = Length::from_nm(2 * STEP);
    let style = TextStyle { size, pen: length(place.style.pen.clamp(thinnest, widest)), ..place.style };
    TextPlace { at: rounded(place.at), style, ..*place }
}
