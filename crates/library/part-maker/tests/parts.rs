use std::collections::BTreeSet;

use allsmith_copper_geometry::distance;
use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    Bounds, Footprint, Frame, Layer, LayerSet, Mount, Pad, PadKind, Patch, Point, Shape, Side, Symbol, Turn,
};
use allsmith_part_maker::{DescribedPart, make};
use serde_json::{Value, json};

fn described(part: Value) -> DescribedPart {
    serde_json::from_value(part).unwrap()
}

/// `count` pins at two sides of a body, as on an SOIC.
fn two_rows(count: usize) -> Value {
    let half = count / 2;
    let height = half as f64 * 1.27;
    let pin =
        |index: usize| json!({ "number": (index + 1).to_string(), "name": format!("P{index}"), "kind": "passive" });
    let pad = |index: usize| {
        let row = if index < half { index } else { count - 1 - index };
        let x = if index < half { -2.7 } else { 2.7 };
        let y = (half as f64 - 1.0) / 2.0 * 1.27 - row as f64 * 1.27;
        json!({ "number": (index + 1).to_string(), "at": [x, y], "size": [1.6, 0.6] })
    };
    json!({
        "name": "Rows",
        "pins": (0..count).map(pin).collect::<Vec<_>>(),
        "body": [3.9, height],
        "pads": (0..count).map(pad).collect::<Vec<_>>(),
    })
}

fn numbers<'a>(all: impl Iterator<Item = &'a String>) -> BTreeSet<&'a str> {
    all.map(String::as_str).filter(|number| !number.is_empty()).collect()
}

fn body(symbol: &Symbol) -> Bounds {
    Bounds::of(symbol.units[0].drawings[0].shape.path()).unwrap()
}

fn drawn(footprint: &Footprint, layer: Layer) -> Vec<Patch> {
    let drawings = footprint.drawings.iter().filter(|drawing| drawing.layer == layer);
    drawings.flat_map(|drawing| drawing.patches()).collect()
}

/// What has to hold for every part.
fn assert_sound(part: &DescribedPart, symbol: &Symbol, footprint: &Footprint) {
    let (pins, pads) = (numbers(symbol.pins().map(|pin| &pin.number)), footprint.pads.iter().map(|pad| &pad.number));
    assert_eq!(pins.len(), part.pins.len());
    assert_eq!(pins, numbers(pads));
    assert_eq!(footprint.pads.len(), part.pads.len());
    let ends: BTreeSet<Point> = symbol.pins().map(|pin| pin.at).collect();
    assert_eq!(ends.len(), part.pins.len(), "two pins end in the same place");
    let box_of_symbol = body(symbol);
    for pin in symbol.pins() {
        assert!(pin.at.x % 1_270_000 == 0 && pin.at.y % 1_270_000 == 0, "{pin:?} is off the grid");
        let inner = Frame::new(pin.at, pin.turn.into()).point(Point::nm(pin.length.nm(), 0));
        assert!(box_of_symbol.contains(inner) && !box_of_symbol.contains(pin.at), "{pin:?} does not end at the box");
    }

    let copper: Vec<Patch> = footprint.pads.iter().flat_map(Pad::patches).collect();
    let around = Bounds::around(&copper).unwrap();
    let courtyard = Bounds::around(&drawn(footprint, Layer::Courtyard(Side::Front))).unwrap();
    assert!(courtyard.contains(around.grown(250_000).min) && courtyard.contains(around.grown(250_000).max));
    for line in drawn(footprint, Layer::Print(Side::Front)) {
        let nearest = copper.iter().map(|pad| distance(pad, &line)).fold(f64::INFINITY, f64::min);
        assert!(nearest >= 199_990.0, "{line:?} is {nearest} nm from a pad");
    }
}

#[test]
fn t_maker_01_lists_become_a_symbol_and_a_footprint() {
    for count in [2, 8, 144] {
        let part = described(two_rows(count));
        let (symbol, footprint) = make(&part).unwrap();
        assert_sound(&part, &symbol, &footprint);
        assert_eq!((symbol.name.as_str(), footprint.name.as_str(), &symbol.prefix[..]), ("Rows", "Rows", "U"));
        assert_eq!(symbol.source.as_ref().unwrap().to_string(), "Own:Rows");
        assert_eq!(symbol.footprint, footprint.source, "a component gets both");
        let dots = footprint.drawings.iter().filter(|drawing| matches!(drawing.shape, Shape::Circle { .. }));
        assert_eq!(dots.count(), 1, "the first pin of {count} has a dot");
    }
}

#[test]
fn t_maker_01_pins_stand_where_people_look_for_them() {
    let pin = |number: &str, name: &str, kind: &str| json!({ "number": number, "name": name, "kind": kind });
    let mut pins = vec![
        pin("1", "EN", "input"),
        pin("2", "OUT", "output"),
        pin("3", "VIN", "power_input"),
        pin("4", "PGND", "power_input"),
        pin("5", "SW", "power_output"),
        pin("6", "SDA", "bidirectional"),
        pin("7", "NC", "free"),
        pin("8", "FB", "input"),
    ];
    pins[7]["side"] = json!("right");
    let pads: Vec<Value> =
        (1..=8).map(|n| json!({ "number": n.to_string(), "at": [n as f64, 0], "size": [0.5, 0.5] })).collect();
    let part = described(json!({ "name": "Converter", "pins": pins, "body": [9, 3], "pads": pads }));
    let (symbol, footprint) = make(&part).unwrap();
    assert_sound(&part, &symbol, &footprint);
    let on = |turn: Turn| {
        let names = symbol.pins().filter(|pin| pin.turn == turn).map(|pin| pin.name.as_str());
        names.collect::<Vec<_>>().join(" ")
    };
    assert_eq!(on(Turn::None), "EN SDA NC");
    assert_eq!(on(Turn::Half), "OUT SW FB");
    assert_eq!(on(Turn::ThreeQuarters), "VIN");
    assert_eq!(on(Turn::Quarter), "PGND");
}

#[test]
fn t_maker_01_pads_of_every_kind() {
    let part = described(json!({
        "name": "Module",
        "prefix": "MOD",
        "height": 3.2,
        "pins": [
            { "number": "1", "name": "A", "kind": "passive" },
            { "number": "2", "name": "B", "kind": "passive" },
            { "number": "EP", "name": "EP", "kind": "power_input" },
        ],
        "body": [6, 6],
        "pads": [
            { "number": "1", "at": [-4, 0], "size": [1.7, 1.7], "form": "rectangle", "hole": [1, 1] },
            { "number": "2", "at": [4, 0], "size": [1.6, 2.4], "form": "oval", "angle": 90, "hole": [1, 1.8] },
            // A pad under the body with holes in it that have the same number.
            { "number": "EP", "at": [0, 0], "size": [3, 3], "form": "rectangle" },
            { "number": "EP", "at": [-0.8, 0], "size": [0.6, 0.6], "form": "oval", "hole": [0.3, 0.3] },
            { "number": "EP", "at": [0.8, 0], "size": [0.6, 0.6], "form": "oval", "hole": [0.3, 0.3] },
            { "at": [0, 4.5], "size": [3.2, 3.2], "hole": [3.2, 3.2] },
        ],
    }));
    let (symbol, footprint) = make(&part).unwrap();
    assert_sound(&part, &symbol, &footprint);
    let kinds: Vec<_> = footprint.pads.iter().map(|pad| pad.kind).collect();
    let through = PadKind::Through;
    assert_eq!(kinds, [through, through, PadKind::Surface, through, through, PadKind::Hole]);
    assert_eq!(footprint.pads[2].layers, LayerSet::from_names(["F.Cu", "F.Mask", "F.Paste"]).unwrap());
    assert_eq!(footprint.pads[0].layers, LayerSet::from_names(["*.Cu", "*.Mask"]).unwrap());
    assert!(footprint.pads[5].is_only_a_hole());
    assert_eq!((footprint.mount, footprint.height.map(|height| height.mm())), (Mount::ThroughHole, Some(3.2)));
}

#[test]
fn t_maker_02_a_list_that_contradicts_itself_is_refused() {
    let set = |path: &str, value: Value| {
        let mut part = two_rows(8);
        *part.pointer_mut(path).unwrap() = value;
        part
    };
    let hole = |hole: Value| {
        let mut part = two_rows(8);
        part["pads"][2]["hole"] = hole;
        part
    };
    let cases = [
        (set("/pins/3/number", json!("1")), "pins[3].number: 1 is the number of pins[0] already"),
        (set("/pins/3/number", json!("9")), "pads[3].number: there is no pin 4"),
        (set("/pads/3/number", json!("3")), "pins[3].number: no pad has the number 4"),
        (set("/pads/3/size", json!([0, 1])), "pads[3].size: must be above 0 mm in both directions"),
        (set("/pads/3/at", json!([-2.7, -0.7])), "pads[3].at: lies on pads[2], which belongs to pin 3"),
        (set("/pads/0/number", json!("")), "pins[0].number: no pad has the number 1"),
        (set("/body", json!([3.9, 0])), "body: must be above 0 mm in both directions"),
        (set("/pins", json!([])), "pins: must hold at least one pin"),
        (hole(json!([1, 1])), "pads[2].hole: must be smaller than the pad"),
        (hole(json!([1.6, 0.6])), "pads[2].number: a hole without copper belongs to no pin"),
        (set("/name", json!(" ")), "name: "),
        (set("/pads/1/at", json!([5000, 0])), "pads[1].at: must be within 1000 mm of the origin"),
    ];
    for (part, expected) in cases {
        let Err(DocError::InvalidArgs { field, reason }) = make(&described(part)) else {
            panic!("not refused: {expected}");
        };
        let found = format!("{field}: {reason}");
        assert!(found.starts_with(expected), "{found} instead of {expected}");
    }
}
