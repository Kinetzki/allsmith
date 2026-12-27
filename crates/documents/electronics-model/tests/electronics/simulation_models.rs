use std::{collections::BTreeSet, env, fs, path::PathBuf};

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    apply::edited_circuit,
    testing::{
        Sample, controller,
        simulating::{diode, double_op_amp, model_from_file, models_from_values, regulator, transistor},
        two_pins,
    },
    *,
};
use serde_json::{Value, json};

fn from_values(kind: &str) -> SimulationModel {
    models_from_values().into_iter().find(|model| model.name == kind).unwrap()
}

/// Pairs such as `A=2`.
fn shown(copy: &ModelCopy) -> String {
    copy.iter().map(|(pin, number)| format!("{pin}={number}")).collect::<Vec<_>>().join(" ")
}

fn matched(model: &SimulationModel, symbol: &Symbol) -> Option<Vec<String>> {
    Some(matching_pins(model, symbol)?.iter().map(shown).collect())
}

#[test]
fn a320_pins_belong_together_when_their_names_say_so() {
    let file = |pins: &[&str]| model_from_file("part", pins, &["*"]);
    let one = |pairs: &str| Some(vec![pairs.to_owned()]);
    for (model, symbol, expected) in [
        (from_values("diode"), diode(), one("A=2 K=1")),
        (from_values("bipolar transistor"), transistor(), one("B=1 C=2 E=3")),
        (file(&["collector", "base", "emitter"]), transistor(), one("base=1 collector=2 emitter=3")),
        (from_values("linear regulator"), regulator(), one("GND=1 IN=3 OUT=2")),
        (from_values("capacitor"), two_pins("C", "C"), one("1=1 2=2")),
        (file(&["C", "B"]), transistor(), None),
        (file(&["C", "B", "E", "S"]), transistor(), None),
        (file(&["C", "B", "X"]), transistor(), None),
        (file(&["VDD", "GND", "SDA", "SCL"]), controller(), None),
    ] {
        assert_eq!(matched(&model, &symbol), expected, "{} with {}", symbol.name, model.name);
    }
}

#[test]
fn a355_the_numbers_in_a_text_say_nothing_about_the_package() {
    let model = model_from_file("1N4148", &["1", "2"], &["*"]);
    assert_eq!(matched(&model, &diode()), None, "1 is the anode in many files, but the cathode in the symbol");
}

#[test]
fn a320_whoever_has_to_say_the_rest_begins_with_the_pairs_that_are_clear() {
    let clear = |pins: &[&str], symbol: &Symbol| {
        let PinPairs { copies, are_complete } = pin_pairs(&model_from_file("part", pins, &["*"]), symbol);
        assert!(!are_complete);
        copies.iter().map(shown).collect::<Vec<_>>()
    };
    assert_eq!(clear(&["1", "2"], &diode()), [""]);
    assert_eq!(clear(&["C", "B", "X"], &transistor()), ["B=1 C=2"]);
    let halves = ["V+=8 V-=4", "V+=8 V-=4"];
    assert_eq!(clear(&["1", "2", "V+", "V-", "5"], &double_op_amp()), halves, "one copy for each half");
    let whole = ["OUTA", "INA-", "INA+", "V-", "INB+", "INB-", "OUTB", "V+"];
    assert_eq!(clear(&whole, &double_op_amp()), ["V+=8 V-=4"], "this model is that of the whole part");
}

#[test]
fn a334_both_halves_of_a_double_op_amp_get_the_model_and_share_the_supply() {
    let halves = ["IN+=3 IN-=2 OUT=1 V+=8 V-=4", "IN+=5 IN-=6 OUT=7 V+=8 V-=4"].map(str::to_owned);
    assert_eq!(matched(&from_values("op amp"), &double_op_amp()), Some(halves.into()));

    let mut third = double_op_amp();
    third.units[1].pins[1].name = "~{SHDN}".into();
    assert_eq!(matched(&from_values("op amp"), &third), None);
}

#[test]
fn t_makemodel_03_values_that_no_part_can_have_are_refused_with_the_field() {
    let refused = |kind: &str, field: &str, value: Value| {
        let mut values = serde_json::to_value(from_values(kind).behavior).unwrap();
        assert!(values[field].is_number(), "{kind} has {field}");
        values[field] = value;
        let behavior: Behavior = serde_json::from_value(values).map_err(|error| error.to_string())?;
        let model = SimulationModel { behavior, ..from_values(kind) };
        match check::simulation_model(&model) {
            Err(DocError::InvalidArgs { field, reason }) => Err(format!("{field} {reason}")),
            other => panic!("{kind} {field}: {other:?}"),
        }
    };
    for model in models_from_values() {
        check::simulation_model(&model).unwrap();
    }
    for (kind, field, value, expected) in [
        ("diode", "forward_current", json!(0), "behavior.forward_current must be above 0"),
        (
            "diode",
            "breakdown_voltage",
            json!(0.7),
            "behavior.breakdown_voltage must be above forward_voltage, which is 0.72",
        ),
        ("mosfet", "gate_voltage", json!(1.1), "behavior.gate_voltage must be above threshold_voltage, which is 1.1"),
        (
            "mosfet",
            "gate_drain_charge",
            json!(6.3e-10 * 15.0),
            "behavior.gate_drain_charge divided by drain_voltage must be below input_capacitance, which is 6.3e-10",
        ),
        (
            "mosfet",
            "drain_voltage",
            json!(2.8),
            "behavior.gate_drain_charge divided by drain_voltage must be below input_capacitance, which is 6.3e-10",
        ),
        ("mosfet", "drain_voltage", json!(0), "behavior.drain_voltage must be above 0"),
        (
            "op amp",
            "highest_output",
            json!(0.005),
            "behavior.highest_output must be above lowest_output, which is 0.005",
        ),
        (
            "op amp",
            "highest_output",
            json!(5.1),
            "behavior.highest_output must not be above supply_voltage, which is 5",
        ),
        ("op amp", "supply_current", json!(-1), "behavior.supply_current must not be below 0"),
        ("op amp", "supply_voltage", json!(1e300), "behavior.supply_voltage must be from 1e-15 to 1e15"),
        ("diode", "capacitance", json!(1e-300), "behavior.capacitance must be from 1e-15 to 1e15"),
        (
            "zener diode",
            "zener_resistance",
            json!(1020),
            "behavior.zener_resistance times zener_current must be below zener_voltage, which is 5.1",
        ),
    ] {
        let refusal: Result<(), String> = refused(kind, field, value);
        assert_eq!(refusal.unwrap_err(), expected);
    }
    assert!(
        serde_json::from_str::<Behavior>(r#"{"origin": "data_sheet", "kind": "fuse", "resistance": 1e999}"#).is_err()
    );
}

/// A usual one, as somebody writes it who does not know these values.
fn mosfet_without(fields: &[&str]) -> DataSheet {
    let mut values = serde_json::to_value(from_values("mosfet").behavior).unwrap();
    let given = values.as_object_mut().unwrap();
    for field in fields.iter().chain(&["origin"]) {
        given.remove(*field).unwrap();
    }
    serde_json::from_value(values).unwrap()
}

#[test]
fn t_elec_28_a_mosfet_says_what_its_values_leave_out() {
    let no_charge = mosfet_without(&["gate_drain_charge", "drain_voltage"]);
    let no_capacitance = mosfet_without(&["input_capacitance", "gate_drain_charge", "drain_voltage"]);
    for (values, expected) in [
        (&no_charge, "the charge between gate and drain, so it switches too fast, "),
        (&no_capacitance, "every capacitance of its gate, so it switches at once, "),
    ] {
        values.check().unwrap();
        let lacks = values.lacks().unwrap();
        assert!(lacks.starts_with(expected), "{lacks}");
        assert!(lacks.ends_with("and a fast edge at its drain does not lift its gate"), "{lacks}");
    }
    for kind in data_sheet_kinds() {
        assert_eq!(kind.usual().lacks(), None, "{}", kind.kind);
    }
}

#[test]
fn t_elec_28_the_charge_between_gate_and_drain_needs_its_voltage_and_the_whole_capacitance() {
    for (missing, expected) in [
        ("drain_voltage", "drain_voltage must be given with gate_drain_charge"),
        ("gate_drain_charge", "gate_drain_charge must be given with drain_voltage"),
        ("input_capacitance", "input_capacitance must be given with gate_drain_charge"),
    ] {
        let refused = mosfet_without(&[missing]).check();
        let Err(DocError::InvalidArgs { field, reason }) = refused else { panic!("{missing}: {refused:?}") };
        assert_eq!(format!("{field} {reason}"), expected);
    }
}

#[test]
fn t_makemodel_04_a_form_can_ask_for_every_value_and_its_usual_ones_make_a_part() {
    let schema = serde_json::to_value(schemars::schema_for!(DataSheet)).unwrap();
    let described = schema["oneOf"].as_array().unwrap();
    let kinds = data_sheet_kinds();
    assert_eq!(kinds.len(), described.len());
    for (kind, described) in kinds.iter().zip(described) {
        assert_eq!(described["properties"]["kind"]["const"], kind.kind);
        let required = described["required"].as_array().unwrap();
        let all: BTreeSet<&str> = described["properties"].as_object().unwrap().keys().map(String::as_str).collect();
        let fields = kind.fields.iter().map(|field| field.name);
        assert_eq!(fields.chain(["kind"]).collect::<BTreeSet<_>>(), all, "{}", kind.kind);
        for field in &kind.fields {
            assert_eq!(field.is_optional, !required.contains(&json!(field.name)), "{} {}", kind.kind, field.name);
            let has_unit = field.usual.is_number() && field.name != "gain";
            assert_eq!(field.unit.is_some(), has_unit, "{} {}", kind.kind, field.name);
        }
        kind.usual().check().unwrap();
        let mut values = serde_json::to_value(kind.usual()).unwrap();
        for field in &kind.fields {
            for choice in field.choices {
                values[field.name] = json!(choice);
                serde_json::from_value::<DataSheet>(values.clone()).unwrap();
            }
        }
    }
}

/// The window's tests and its demo use them.
#[test]
fn export_the_kinds_of_data_sheets() {
    let folder = PathBuf::from(env::var_os("TS_RS_EXPORT_DIR").expect("cargo sets it")).join("samples");
    fs::create_dir_all(&folder).unwrap();
    let text = serde_json::to_string_pretty(&data_sheet_kinds()).unwrap() + "\n";
    fs::write(folder.join("dataSheets.json"), text).unwrap();
}

#[test]
fn a_text_without_pins_or_lines_is_no_model() {
    let model = model_from_file("part", &["A", "K"], &["*"]);
    check::simulation_model(&model).unwrap();
    type Damage = fn(&mut ModelText);
    let cases: [(&str, Damage); 6] = [
        ("behavior.entry", |text| text.entry = " ".into()),
        ("behavior.pins", |text| text.pins.clear()),
        ("behavior.pins[1]", |text| text.pins[1] = "a".into()),
        ("behavior.lines", |text| text.lines.clear()),
        ("behavior.lines[0]", |text| text.lines[0] = "*\n.control".into()),
        ("behavior.file", |text| text.file = Some(String::new())),
    ];
    for (expected, damage) in cases {
        let mut damaged = model.clone();
        let Behavior::File(text) = &mut damaged.behavior else { panic!("{damaged:?}") };
        damage(text);
        let Err(DocError::InvalidArgs { field, .. }) = check::simulation_model(&damaged) else { panic!("{expected}") };
        assert_eq!(field, expected);
    }
}

#[test]
fn t_elec_25_only_the_named_components_get_a_model_or_are_left_out() {
    let mut sample = Sample::new();
    sample.symbols.push(diode().into());
    sample.simulation_models.push(from_values("diode").into());
    let sample = sample.with("D", &["D1", "D2", "D3"]);
    let model = &sample.simulation_models[0];
    let simulation = ComponentSimulation::given(model.id, matching_pins(model, sample.symbol("D")).unwrap());
    let set = |circuit: &Circuit, references: &[&str], simulation: Option<&ComponentSimulation>| {
        let components = references.iter().map(|reference| circuit.by_reference(reference).unwrap().id).collect();
        let edit = CircuitEdit::SetSimulation { components, simulation: simulation.cloned() };
        edited_circuit(circuit, sample.catalog(), &[edit])
    };
    let kinds = |circuit: &Circuit| {
        let kind = |component: &std::sync::Arc<Component>| component.simulation.clone();
        circuit.components.iter().map(kind).collect::<Vec<_>>()
    };
    let one = set(&sample.circuit, &["D1"], Some(&simulation)).unwrap();
    assert_eq!(kinds(&one), [Some(simulation.clone()), None, None]);
    let all = set(&one, &["D1", "D2", "D3"], Some(&simulation)).unwrap();
    assert_eq!(kinds(&all), [Some(simulation.clone()), Some(simulation.clone()), Some(simulation.clone())]);
    let left_out = set(&all, &["D3"], Some(&ComponentSimulation::LeftOut)).unwrap();
    assert_eq!(kinds(&left_out)[2], Some(ComponentSimulation::LeftOut));
    assert_eq!(kinds(&set(&left_out, &["D3"], None).unwrap())[2], None);

    let refused = |change: fn(&mut SimulationModelId, &mut Vec<ModelCopy>)| {
        let mut wrong = simulation.clone();
        let ComponentSimulation::Model { model, copies, .. } = &mut wrong else { panic!("{wrong:?}") };
        change(model, copies);
        set(&sample.circuit, &["D1"], Some(&wrong)).unwrap_err().to_string()
    };
    let unknown = refused(|model, _| *model = SimulationModelId::new());
    assert!(unknown.starts_with("simulation model "), "{unknown}");
    assert!(refused(|_, copies| copies.clear()).contains("at least one copy"));
    assert!(refused(|_, copies| drop(copies[0].insert("X".into(), "1".into()))).contains("has no pin X"));
    assert_eq!(refused(|_, copies| drop(copies[0].insert("A".into(), "3".into()))), "pin 3 does not exist");
}

#[test]
fn a_new_component_can_bring_its_model_along() {
    let mut sample = Sample::new();
    sample.symbols.push(diode().into());
    sample.simulation_models.push(from_values("diode").into());
    let model = &sample.simulation_models[0];
    let copies = matching_pins(model, sample.symbol("D")).unwrap();
    let simulation = Some(ComponentSimulation::given(model.id, copies));
    let component = Component { simulation, ..sample.component("D", "D1") };
    let add = |catalog| {
        edited_circuit(&sample.circuit, catalog, &[CircuitEdit::AddComponent { component: component.clone() }])
    };
    let circuit = add(sample.catalog()).unwrap();
    assert_eq!(check::broken_circuit_links(&circuit, sample.catalog()), []);
    let without = Catalog { simulation_models: &[], ..sample.catalog() };
    assert!(add(without).is_err());
    let broken = check::broken_circuit_links(&circuit, without);
    assert_eq!(broken.len(), 1, "{broken:?}");
}
