use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Calculation, Measurement, TestSetup};
use serde_json::{Value, json};

/// A field and the change that makes it wrong.
type Case = (&'static str, fn(&mut Value));

fn read(change: impl FnOnce(&mut Value)) -> TestSetup {
    let mut setup = json!({
        "sources": [
            { "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5 } } },
            {
                "name": "bias",
                "plus": { "net": "VREF" },
                "minus": { "pin": "R1.2" },
                "gives": { "voltage": { "type": "sine", "amplitude": -1.5, "frequency": 1000 } },
                "inner_resistance": 50,
            },
        ],
        "loads": [
            { "name": "lamp", "plus": { "net": "OUT" }, "draws": { "current": 0.02 } },
            { "name": "heater", "plus": { "net": "OUT" }, "draws": { "resistance": 8 } },
        ],
        "calculation": { "type": "over_time", "duration": 0.005, "start": "from_zero" },
        "currents": ["R1.1"],
        "measurements": [
            { "name": "output", "of": { "voltage": { "plus": { "net": "OUT" } } }, "value": { "type": "at_time", "time": 0.001 } },
            {
                "name": "ripple",
                "of": { "current": "R1.1" },
                "value": { "type": "ripple" },
                "during": { "from": 0.001, "to": 0.002 },
                "at_least": 0,
                "at_most": 0.1,
            },
        ],
    });
    change(&mut setup);
    serde_json::from_value(setup).unwrap()
}

fn wrong_field(change: impl FnOnce(&mut Value)) -> String {
    match read(change).check().unwrap_err() {
        DocError::InvalidArgs { field, .. } => field,
        other => panic!("{other}"),
    }
}

#[test]
fn a_test_setup_is_checked_without_a_circuit() {
    read(|_| ()).check().unwrap();
    read(|setup| setup["measurements"][0]["value"]["time"] = json!(0.005)).check().unwrap();
    let cases: [Case; 18] = [
        ("zero", |setup| setup["zero"] = json!(" ")),
        ("calculation.duration", |setup| setup["calculation"]["duration"] = json!(0)),
        ("calculation.largest_step", |setup| setup["calculation"]["largest_step"] = json!(-1e-6)),
        ("calculation.largest_step", |setup| setup["calculation"]["largest_step"] = json!(0.006)),
        ("sources[1].name", |setup| setup["sources"][1]["name"] = json!("supply")),
        ("sources[0].name", |setup| setup["sources"][0]["name"] = json!("")),
        ("sources[0].plus", |setup| setup["sources"][0]["plus"]["net"] = json!("a\nb")),
        ("sources[0].plus", |setup| setup["sources"][0]["plus"] = json!({ "pin": "R1" })),
        ("sources[1].minus", |setup| setup["sources"][1]["minus"] = json!({ "net": "VREF" })),
        ("sources[1].inner_resistance", |setup| setup["sources"][1]["inner_resistance"] = json!(0)),
        ("sources[1].inner_resistance", |setup| {
            setup["sources"][1]["gives"] = json!({ "current": { "type": "constant", "value": 1 } });
        }),
        ("loads[0].name", |setup| setup["loads"][0]["name"] = json!("bias")),
        ("loads[1].name", |setup| setup["loads"][1]["name"] = json!("lamp")),
        ("loads[0].draws.current", |setup| setup["loads"][0]["draws"]["current"] = json!(-1)),
        ("loads[1].draws.resistance", |setup| setup["loads"][1]["draws"]["resistance"] = json!(0)),
        ("currents[0]", |setup| setup["currents"][0] = json!(".1")),
        ("measurements[1].name", |setup| setup["measurements"][1]["name"] = json!("output")),
        ("calculation.input", |setup| {
            setup["calculation"] = json!({ "type": "over_frequency", "from": 1, "to": 2, "input": "lamp" });
        }),
    ];
    for (field, change) in cases {
        assert_eq!(wrong_field(change), field);
    }
}

#[test]
fn a_signal_goes_on_in_time() {
    let with = |signal: Value| read(|setup| setup["sources"][0]["gives"] = json!({ "voltage": signal }));
    let many: Vec<[f64; 2]> = (0..10_001).map(|point| [f64::from(point), 0.0]).collect();
    for signal in [
        json!({ "type": "sine", "offset": 2.5, "amplitude": 1, "frequency": 1e6 }),
        json!({ "type": "pulses", "high": 5 }),
        json!({ "type": "pulses", "high": 5, "delay": 1, "width": 2 }),
        json!({ "type": "pulses", "low": 5, "high": 0, "rise": 1, "fall": 1, "width": 2, "period": 5 }),
        json!({ "type": "points", "points": [[0, 0], [1, 5], [1.5, -5]] }),
        json!({ "type": "points", "points": many[..10_000] }),
    ] {
        with(signal).check().unwrap();
    }
    for (field, signal) in [
        ("frequency", json!({ "type": "sine", "amplitude": 1, "frequency": 0 })),
        ("delay", json!({ "type": "pulses", "high": 5, "delay": -1 })),
        ("rise", json!({ "type": "pulses", "high": 5, "rise": 0 })),
        ("width", json!({ "type": "pulses", "high": 5, "period": 1 })),
        ("period", json!({ "type": "pulses", "high": 5, "width": 1, "period": 1 })),
        ("period", json!({ "type": "pulses", "high": 5, "rise": 1, "fall": 1, "width": 2, "period": 4 })),
        ("points", json!({ "type": "points", "points": [] })),
        ("points", json!({ "type": "points", "points": many })),
        ("points[0]", json!({ "type": "points", "points": [[-1, 0]] })),
        ("points[2]", json!({ "type": "points", "points": [[0, 0], [1, 5], [1, 0]] })),
    ] {
        let Err(DocError::InvalidArgs { field: wrong, .. }) = with(signal).check() else { panic!("{field}") };
        assert_eq!(wrong, format!("sources[0].gives.voltage.{field}"));
    }
}

#[test]
fn a_measurement_belongs_to_its_calculation() {
    let voltage = json!({ "voltage": { "plus": { "net": "OUT" } } });
    let at_rest = json!({ "type": "at_rest" });
    let over_time = json!({ "type": "over_time", "duration": 1 });
    let over_frequency = json!({ "type": "over_frequency", "from": 10, "to": 1000, "input": "supply" });
    let with = |calculation: &Value, of: &Value, value: Value, more: Value| {
        read(|setup| {
            setup["calculation"] = calculation.clone();
            setup["measurements"] = json!([{ "name": "a", "of": of, "value": value }]);
            let Value::Object(more) = more else { panic!("{more}") };
            more.into_iter().for_each(|(name, value)| setup["measurements"][0][name] = value);
        })
        .check()
    };
    let power = json!({ "power": "R1" });
    for (calculation, value) in [
        (&at_rest, json!({ "type": "at_rest" })),
        (&over_time, json!({ "type": "reached", "level": 3 })),
        (&over_time, json!({ "type": "effective" })),
        (&over_frequency, json!({ "type": "gain", "frequency": 1000 })),
        (&over_frequency, json!({ "type": "cutoff" })),
    ] {
        with(calculation, &voltage, value, json!({})).unwrap();
    }
    with(&over_time, &power, json!({ "type": "average" }), json!({ "during": { "from": 0.5 } })).unwrap();

    let highest = || json!({ "type": "highest" });
    let gain = |frequency: f64| json!({ "type": "gain", "frequency": frequency });
    let same = json!({ "voltage": { "plus": { "net": "OUT" }, "minus": { "net": "OUT" } } });
    for (field, calculation, of, value, more) in [
        ("value", &at_rest, &voltage, highest(), json!({})),
        ("value", &over_time, &voltage, json!({ "type": "at_rest" }), json!({})),
        ("value", &over_time, &voltage, json!({ "type": "highest_gain" }), json!({})),
        ("value", &over_frequency, &voltage, highest(), json!({})),
        ("value.time", &over_time, &voltage, json!({ "type": "at_time", "time": 1.1 }), json!({})),
        ("value.time", &over_time, &voltage, json!({ "type": "at_time", "time": -1 }), json!({})),
        ("value.frequency", &over_frequency, &voltage, gain(1001.0), json!({})),
        ("value.frequency", &over_frequency, &voltage, gain(9.0), json!({})),
        ("of.voltage.minus", &over_time, &same, highest(), json!({})),
        ("of.current", &over_time, &json!({ "current": "R1" }), highest(), json!({})),
        ("of.power", &over_time, &json!({ "power": "" }), highest(), json!({})),
        ("of.power", &over_frequency, &power, gain(100.0), json!({})),
        ("during", &at_rest, &voltage, json!({ "type": "at_rest" }), json!({ "during": {} })),
        ("during", &over_time, &voltage, json!({ "type": "at_time", "time": 1 }), json!({ "during": {} })),
        ("during.to", &over_time, &voltage, highest(), json!({ "during": { "to": 1.1 } })),
        ("during.from", &over_time, &voltage, highest(), json!({ "during": { "from": 1 } })),
        ("during.from", &over_time, &voltage, highest(), json!({ "during": { "from": -1 } })),
        ("at_most", &over_time, &voltage, highest(), json!({ "at_least": 2, "at_most": 1 })),
    ] {
        let Err(DocError::InvalidArgs { field: wrong, .. }) = with(calculation, of, value, more) else {
            panic!("{field}")
        };
        assert_eq!(wrong, format!("measurements[0].{field}"));
    }
}

#[test]
fn a_calculation_over_frequency_needs_an_input_and_a_range() {
    let over = |change: fn(&mut Value)| {
        move |setup: &mut Value| {
            setup["measurements"] = json!([]);
            setup["calculation"] = json!({ "type": "over_frequency", "from": 10, "to": 1e5, "input": "supply" });
            change(&mut setup["calculation"]);
        }
    };
    let setup = read(over(|_| ()));
    setup.check().unwrap();
    assert!(matches!(setup.calculation, Calculation::OverFrequency { points_per_decade: 20, .. }), "A311");
    let cases: [Case; 5] = [
        ("calculation.from", |calculation| calculation["from"] = json!(0)),
        ("calculation.to", |calculation| calculation["to"] = json!(10)),
        ("calculation.points_per_decade", |calculation| calculation["points_per_decade"] = json!(0)),
        ("calculation.points_per_decade", |calculation| calculation["points_per_decade"] = json!(1001)),
        ("calculation.input", |calculation| calculation["input"] = json!("VIN")),
    ];
    for (field, change) in cases {
        assert_eq!(wrong_field(over(change)), field);
    }
}

#[test]
fn numbers_without_an_end_and_unknown_fields_are_no_test_setup() {
    let measurement =
        r#"{"name": "a", "of": {"voltage": {"plus": {"net": "A"}}}, "value": {"type": "at_time", "time": 1e999}}"#;
    assert!(serde_json::from_str::<Measurement>(measurement).is_err());
    assert!(serde_json::from_str::<Measurement>(&measurement.replace("1e999", "1")).is_ok());
    assert!(serde_json::from_str::<Measurement>(&measurement.replace("1e999", "1, \"until\": 2")).is_err());
    assert!(serde_json::from_str::<Measurement>(&measurement.replace("1e999}", "1}, \"until\": 2")).is_err());
}
