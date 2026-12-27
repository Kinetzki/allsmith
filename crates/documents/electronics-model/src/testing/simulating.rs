//! What simulations need: parts with models, the models themselves, and test setups.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::parts::{pin, symbol};
use crate::*;

fn part(name: &str, prefix: &str, pins: &[(&str, &str, PinKind)]) -> Symbol {
    symbol(name, prefix, unit(pins))
}

/// The pins stand one below the other.
fn unit(pins: &[(&str, &str, PinKind)]) -> SymbolUnit {
    let place = |index: i64| Point::um(-5080, -2540 * index);
    let pins = (0..).zip(pins).map(|(index, (number, name, kind))| pin(number, name, *kind, place(index), Turn::None));
    SymbolUnit { pins: pins.collect(), ..SymbolUnit::default() }
}

/// As in KiCad: 1 is the cathode, 2 the anode.
pub fn diode() -> Symbol {
    part("D", "D", &[("1", "K", PinKind::Passive), ("2", "A", PinKind::Passive)])
}

/// Its pins stand in another order than those of a model.
pub fn transistor() -> Symbol {
    part("BC847", "Q", &[("1", "B", PinKind::Input), ("2", "C", PinKind::Passive), ("3", "E", PinKind::Passive)])
}

pub fn mosfet() -> Symbol {
    part("Q_NMOS", "Q", &[("1", "G", PinKind::Input), ("2", "D", PinKind::Passive), ("3", "S", PinKind::Passive)])
}

pub fn regulator() -> Symbol {
    let pins = [("1", "GND", PinKind::PowerInput), ("2", "VO", PinKind::PowerOutput), ("3", "VI", PinKind::PowerInput)];
    part("AMS1117-3.3", "U", &pins)
}

/// As in KiCad: a unit for each half, whose outputs have no names, and a third one for the supply.
pub fn double_op_amp() -> Symbol {
    let half = |out, minus, plus| {
        unit(&[(out, "", PinKind::Output), (minus, "-", PinKind::Input), (plus, "+", PinKind::Input)])
    };
    let supply = unit(&[("8", "V+", PinKind::PowerInput), ("4", "V-", PinKind::PowerInput)]);
    Symbol { units: vec![half("1", "2", "3"), half("7", "6", "5"), supply], ..part("LM358", "U", &[]) }
}

/// The lines have to be those that a component with these pins needs.
pub fn model_from_file(name: &str, pins: &[&str], lines: &[&str]) -> SimulationModel {
    let texts = |texts: &[&str]| texts.iter().map(|text| (*text).to_owned()).collect();
    let behavior = Behavior::File(ModelText {
        file: Some(format!("{name}.lib")),
        entry: name.into(),
        pins: texts(pins),
        values: BTreeMap::new(),
        lines: texts(lines),
    });
    SimulationModel { id: SimulationModelId::new(), name: name.into(), behavior }
}

/// One for each kind of values, each with those of a usual part.
pub fn models_from_values() -> Vec<SimulationModel> {
    let named = data_sheet_kinds().into_iter().map(|kind| SimulationModel {
        id: SimulationModelId::new(),
        name: kind.kind.replace('_', " "),
        behavior: Behavior::DataSheet(kind.usual()),
    });
    named.collect()
}

/// With every kind of source, load, calculation, variation, measurement and curve. They name nets, pins and components
/// that a circuit need not have.
pub fn every_test_setup() -> Vec<SavedSetup> {
    let voltage = |signal: Value| json!({ "voltage": signal });
    let source = |name: &str, gives: Value| json!({ "name": name, "plus": { "net": name }, "gives": gives });
    let over = |of: Value, value: Value| json!({ "name": value.to_string(), "of": of, "value": value });
    let output = || json!({ "voltage": { "plus": { "net": "OUT" }, "minus": { "pin": "R1.2" } } });
    let mut battery = source("battery", voltage(json!({ "type": "constant", "value": 12 })));
    battery["inner_resistance"] = json!(0.05);
    battery["minus"] = json!({ "pin": "U1.2" });
    let mut within = over(json!({ "current": "R1.1" }), json!({ "type": "average" }));
    within["during"] = json!({ "from": 0.001, "to": 0.002 });
    within["at_least"] = json!(-0.001);
    within["at_most"] = json!(0.1);
    let over_time = json!({
        "zero": "GND",
        "sources": [
            battery,
            source("sine", voltage(json!({ "type": "sine", "offset": 1, "amplitude": 0.1, "frequency": 1000 }))),
            source("clock", voltage(json!({
                "type": "pulses", "low": -5, "high": 5, "delay": 1e-6, "rise": 1e-9, "fall": 2e-9, "width": 1e-6, "period": 3e-6
            }))),
            source("noise", json!({ "current": { "type": "points", "points": [[0, 0], [0.001, 0.1], [0.002, -0.1]] } })),
        ],
        "loads": [
            { "name": "lamp", "plus": { "net": "OUT" }, "draws": { "current": 0.02 } },
            { "name": "heater", "plus": { "net": "OUT" }, "minus": { "net": "VCC" }, "draws": { "resistance": 8 } },
        ],
        "calculation": { "type": "over_time", "duration": 0.01, "start": "from_zero", "largest_step": 1e-7 },
        "currents": ["R1.1", "U1.3"],
        "measurements": [
            within,
            over(output(), json!({ "type": "at_time", "time": 0.001 })),
            over(output(), json!({ "type": "lowest" })),
            over(output(), json!({ "type": "highest" })),
            over(output(), json!({ "type": "effective" })),
            over(output(), json!({ "type": "ripple" })),
            over(output(), json!({ "type": "frequency" })),
            over(json!({ "power": "R1" }), json!({ "type": "reached", "level": 0.25 })),
        ],
        "variation": {
            "type": "tolerances",
            "way": { "type": "random", "runs": 250, "starting_number": 7 },
            "of": { "resistors": 1, "capacitors": 20, "inductors": 10, "sources": 0.5 },
        },
    });
    let input = || source("input", voltage(json!({ "type": "constant", "value": 0 })));
    let over_frequency = json!({
        "sources": [input()],
        "calculation": { "type": "over_frequency", "from": 1, "to": 1e6, "points_per_decade": 50, "input": "input" },
        "measurements": [
            over(output(), json!({ "type": "gain", "frequency": 1000 })),
            over(output(), json!({ "type": "angle", "frequency": 1000 })),
            over(output(), json!({ "type": "highest_gain" })),
            over(output(), json!({ "type": "cutoff", "towards": "lower_frequencies" })),
        ],
        "variation": { "type": "sweep", "of": { "component": "R1" }, "values": { "list": [1000, 2200, 4700] } },
    });
    let at_rest = |variation: Value| {
        json!({
            "sources": [input()],
            "calculation": { "type": "at_rest" },
            "measurements": [over(output(), json!({ "type": "at_rest" }))],
            "variation": variation,
        })
    };
    let range = |from: f64, to: f64| json!({ "range": { "from": from, "to": to, "count": 11 } });
    let setups = [
        ("Switching on", over_time),
        ("Filter", over_frequency),
        ("At rest", at_rest(Value::Null)),
        ("Input", at_rest(json!({ "type": "sweep", "of": { "source": "input" }, "values": range(0.0, 5.0) }))),
        ("Heat", at_rest(json!({ "type": "temperatures", "values": range(-40.0, 85.0) }))),
        ("Worst case", at_rest(json!({ "type": "tolerances", "way": { "type": "extremes" } }))),
    ];
    let saved = setups.map(|(name, setup)| SavedSetup {
        id: TestSetupId::new(),
        name: name.into(),
        setup: serde_json::from_value(setup).expect("this is a test setup"),
        shown: vec![ShownCurve::Net("OUT".into()), ShownCurve::Pin("U1.3".into()), ShownCurve::Current("R1.1".into())],
    });
    saved.into()
}
