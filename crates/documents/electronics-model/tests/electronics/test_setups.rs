use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Calculation, Measurement, TestSetup};
use serde_json::{Value, json};

/// A field and the change that makes it wrong.
type Case = (&'static str, fn(&mut Value));

fn read(change: impl FnOnce(&mut Value)) -> TestSetup {
    let mut setup = json!({
        "sources": [
            { "name": "supply", "plus": { "net": "VIN" }, "gives": { "type": "constant_voltage", "volts": 5 } },
            {
                "name": "bias",
                "plus": { "net": "VREF" },
                "minus": { "net": "VIN" },
                "gives": { "type": "constant_voltage", "volts": -1.5 },
            },
        ],
        "calculation": { "type": "over_time", "duration": 0.005, "start": "from_zero" },
        "measurements": [
            { "name": "output", "plus": { "net": "OUT" }, "value": { "type": "at_time", "time": 0.001 } },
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
    let cases: [Case; 12] = [
        ("zero", |setup| setup["zero"] = json!(" ")),
        ("calculation.duration", |setup| setup["calculation"]["duration"] = json!(0)),
        ("calculation.largest_step", |setup| setup["calculation"]["largest_step"] = json!(-1e-6)),
        ("calculation.largest_step", |setup| setup["calculation"]["largest_step"] = json!(0.006)),
        ("sources[1].name", |setup| setup["sources"][1]["name"] = json!("supply")),
        ("sources[0].name", |setup| setup["sources"][0]["name"] = json!("")),
        ("sources[0].plus", |setup| setup["sources"][0]["plus"]["net"] = json!("a\nb")),
        ("sources[1].minus", |setup| setup["sources"][1]["minus"]["net"] = json!("VREF")),
        ("measurements[0].value.time", |setup| setup["measurements"][0]["value"]["time"] = json!(0.0051)),
        ("measurements[0].value.time", |setup| setup["measurements"][0]["value"]["time"] = json!(-1)),
        ("measurements[0].value", |setup| setup["measurements"][0]["value"] = json!({ "type": "at_rest" })),
        ("measurements[0].value", |setup| setup["calculation"] = json!({ "type": "at_rest" })),
    ];
    for (field, change) in cases {
        assert_eq!(wrong_field(change), field);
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
    let measurement = r#"{"name": "a", "plus": {"net": "A"}, "value": {"type": "at_time", "time": 1e999}}"#;
    assert!(serde_json::from_str::<Measurement>(measurement).is_err());
    assert!(serde_json::from_str::<Measurement>(&measurement.replace("1e999", "1")).is_ok());
    assert!(serde_json::from_str::<Measurement>(&measurement.replace("1e999", "1, \"until\": 2")).is_err());
}
