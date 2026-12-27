//! Components get models that say how they behave in a simulation.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    Behavior, CircuitEdit, ComponentSimulation, DataSheet, LibraryRef, ModelCopy, ModelText, SimulationModel, Symbol,
    testing::{
        Sample,
        simulating::{diode, double_op_amp, model_from_file, models_from_values, regulator, transistor},
    },
};
use allsmith_kicad_format::{LeftOut, PartModel};
use allsmith_part_library::PartSimulation;
use allsmith_session::{
    Actor, CircuitStep, DraftRequest, ErrorCode, GivenModel, HostMode, ModelRequest, ModelSource, NewComponent,
    SessionError, StatedPins, testing::samples::electronics,
};
use serde_json::{Value, json};

use crate::common::{Rig, code};

const REGULATOR: &str = "* made by somebody\n.subckt REG GND IN OUT\ne1 OUT GND IN GND 0.5\n.ends REG\n";

/// Two equal diodes and another one, a transistor, a regulator and a double op-amp.
struct Bench {
    rig: Rig,
    sample: Sample,
}

impl Bench {
    fn new() -> Self {
        let mut sample = Sample::new();
        sample.symbols.extend([diode(), transistor(), regulator(), double_op_amp()].map(Arc::new));
        let mut sample = sample
            .with("D", &["D1", "D2", "D3"])
            .with("BC847", &["Q1"])
            .with("AMS1117-3.3", &["U1"])
            .with("LM358", &["U2"]);
        let values = ["1N4148", " 1N4148 ", "BAT54", "", "AMS1117-3.3", "LM358"];
        for (component, value) in sample.circuit.components.iter_mut().zip(values) {
            Arc::make_mut(component).value = value.into();
        }
        let rig = Rig::app();
        rig.user(electronics(&sample, sample.board())).unwrap();
        Self { rig, sample }
    }

    fn request(&self, references: &[&str], source: ModelSource) -> ModelRequest {
        ModelRequest {
            actor: Actor::User,
            base_revision: None,
            circuit: self.sample.circuit.id,
            components: references.iter().map(|reference| self.sample.id_of(reference)).collect(),
            and_alike: false,
            source,
            pins: None,
        }
    }

    fn give(&self, references: &[&str], source: ModelSource) -> Result<GivenModel, SessionError> {
        self.rig.session.give_simulation_model(self.request(references, source))
    }

    fn simulation(&self, reference: &str) -> Option<ComponentSimulation> {
        let project = self.rig.session.snapshot().project.clone();
        project.circuits[0].by_reference(reference).unwrap().simulation.clone()
    }

    fn models(&self) -> Vec<Arc<SimulationModel>> {
        self.rig.session.snapshot().project.simulation_models.clone()
    }

    /// The reason why nothing was changed.
    #[track_caller]
    fn refused(&self, request: ModelRequest) -> SessionError {
        let before = self.rig.fingerprint();
        let error = self.rig.session.give_simulation_model(request).unwrap_err();
        assert_eq!(self.rig.fingerprint(), before, "{error}");
        error
    }
}

fn text(text: &str) -> ModelSource {
    ModelSource::Text { text: text.into(), entry: None, values: BTreeMap::new() }
}

fn file(path: &str) -> ModelSource {
    ModelSource::File { path: path.into(), entry: None, values: BTreeMap::new() }
}

fn values(name: &str) -> DataSheet {
    let model = models_from_values().into_iter().find(|model| model.name == name).unwrap();
    let Behavior::DataSheet(values) = model.behavior else { panic!("{name}") };
    values
}

fn data_sheet(name: &str) -> ModelSource {
    ModelSource::DataSheet { name: None, values: values(name) }
}

fn pins(pairs: Value) -> Option<Vec<StatedPins>> {
    Some(serde_json::from_value(pairs).unwrap())
}

#[test]
fn t_session_40_a_model_and_its_component_are_one_undo_step() {
    let bench = Bench::new();
    bench.rig.repository.add_external("models/reg.lib", REGULATOR);
    for (reference, source, name, file) in [
        ("U1", file("models/reg.lib"), "REG", Some("reg.lib")),
        ("U1", text(REGULATOR), "REG", None),
        ("D1", data_sheet("diode"), "1N4148", None),
        ("Q1", data_sheet("bipolar transistor"), "Q1", None),
    ] {
        let before = bench.rig.session.snapshot();
        let given = bench.give(&[reference], source).unwrap();
        let after = bench.rig.session.snapshot();
        assert_eq!(
            (after.revision, &*after.undo.as_ref().unwrap().label),
            (before.revision + 1, "Add simulation model")
        );
        let [model] = &bench.models()[..] else { panic!("one model") };
        assert_eq!((model.id, &*model.name), (given.model, name));
        assert_eq!(model.behavior.text().and_then(|text| text.file.as_deref()), file);
        assert_eq!(bench.simulation(reference).unwrap().model(), Some(given.model));
        assert_eq!(given.components, [bench.sample.id_of(reference)]);
        bench.rig.session.undo(Actor::User, None).unwrap();
        assert_eq!(bench.rig.session.snapshot().project, before.project);
    }
}

#[test]
fn t_session_40_others_with_the_same_value_get_the_model_only_when_asked() {
    let bench = Bench::new();
    bench.give(&["D1"], data_sheet("diode")).unwrap();
    assert_eq!([bench.simulation("D2"), bench.simulation("D3")], [None, None]);

    let request = ModelRequest { and_alike: true, ..bench.request(&["D1"], data_sheet("diode")) };
    let given = bench.rig.session.give_simulation_model(request).unwrap();
    assert_eq!(given.components, ["D1", "D2"].map(|reference| bench.sample.id_of(reference)));
    assert_eq!(bench.simulation("D2"), bench.simulation("D1"));
    assert_eq!((bench.simulation("D3"), bench.models().len()), (None, 1), "an equal model is used again");
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Set simulation model");

    let again = bench.give(&["D1", "D2"], ModelSource::Project { model: given.model }).unwrap();
    assert_eq!((again.outcome.revision, again.outcome.changed), (given.outcome.revision, vec![]), "nothing is new");
}

#[test]
fn a_typed_model_goes_when_nobody_uses_it_any_longer() {
    let bench = Bench::new();
    let other = || {
        let DataSheet::Diode { forward_current, breakdown_voltage, capacitance, .. } = values("diode") else {
            panic!()
        };
        let forward_voltage = 0.31.try_into().unwrap();
        let values = DataSheet::Diode { forward_voltage, forward_current, breakdown_voltage, capacitance };
        ModelSource::DataSheet { name: Some("Schottky".into()), values }
    };
    let names = || bench.models().iter().map(|model| model.name.clone()).collect::<Vec<_>>();
    bench.give(&["D1", "D2"], data_sheet("diode")).unwrap();
    bench.give(&["D1"], other()).unwrap();
    assert_eq!(names(), ["1N4148", "Schottky"], "D2 still has the first one");
    bench.give(&["D2"], other()).unwrap();
    assert_eq!(names(), ["Schottky"]);
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(names(), ["1N4148", "Schottky"]);

    let from_file = bench.give(&["U1"], text(REGULATOR)).unwrap().model;
    bench.give(&["U1"], data_sheet("linear regulator")).unwrap();
    assert!(bench.models().iter().any(|model| model.id == from_file), "nobody could type that again");
}

#[test]
fn t_session_41_pins_that_do_not_clearly_match_are_refused_with_both_lists() {
    let bench = Bench::new();
    let op_amp = "* PINOUT +IN -IN VCC VEE OUT\n.subckt AMP 1 2 VCC VEE OUT\n* 1 is +IN\ne1 OUT 0 1 2 1e5\n.ends AMP\n";
    let request = || bench.request(&["U2"], text(op_amp));
    let error = bench.refused(request());
    assert_eq!(error.code, ErrorCode::PinsUnmatched);
    assert_eq!((&error.details["model"], &error.details["component"]), (&json!("AMP"), &json!("U2")));
    assert_eq!(error.details["model_pins"], json!(["1", "2", "VCC", "VEE", "OUT"]));
    let numbers: Vec<&str> =
        error.details["component_pins"].as_array().unwrap().iter().map(|pin| pin["number"].as_str().unwrap()).collect();
    assert_eq!(numbers, ["1", "2", "3", "7", "6", "5", "8", "4"]);
    assert_eq!(error.details["clear"], json!([{ "VCC": "8", "VEE": "4" }, { "VCC": "8", "VEE": "4" }]));
    assert_eq!(error.details["notes"], json!(["PINOUT +IN -IN VCC VEE OUT", "1 is +IN"]));

    let halves = json!([
        { "1": "3", "2": "2", "vcc": "8", "vee": "4", "out": "1" },
        { "1": "5", "2": "6", "vcc": "8", "vee": "4", "out": "7" },
    ]);
    bench.rig.session.give_simulation_model(ModelRequest { pins: pins(halves), ..request() }).unwrap();
    let Some(ComponentSimulation::Model { copies, .. }) = bench.simulation("U2") else { panic!("it has a model") };
    assert_eq!(
        copies[1],
        [("1", "5"), ("2", "6"), ("OUT", "7"), ("VCC", "8"), ("VEE", "4")]
            .map(|(name, number)| (name.to_owned(), number.to_owned()))
            .into()
    );
}

#[test]
fn t_session_41_stated_pins_have_to_be_complete() {
    let bench = Bench::new();
    let with = |stated: Value| ModelRequest { pins: pins(stated), ..bench.request(&["U1"], text(REGULATOR)) };
    for (stated, words) in [
        (json!([{ "GND": "1", "IN": "3" }]), "OUT"),
        (json!([{ "GND": "1", "IN": "3", "OUT": "2", "EN": "4" }]), "no pin EN"),
        (json!([{ "GND": "1", "IN": "3", "in": "3", "OUT": "2" }]), "say once"),
        (json!([{ "GND": "1", "IN": "9", "OUT": "2" }]), "9"),
        (json!([]), "copies"),
    ] {
        let error = bench.refused(with(stated));
        assert!(error.message.contains(words), "{words}: {error}");
    }
    let given = bench.rig.session.give_simulation_model(with(json!([{ "GND": "1", "IN": "3", "OUT": null }])));
    given.expect("a pin can stay open");
}

#[test]
fn t_session_41_a_part_with_another_number_of_pins_or_with_other_names_is_refused() {
    let bench = Bench::new();
    for (reference, model) in [
        ("U1", ".subckt REG GND IN\nr1 GND IN 1\n.ends REG"),
        ("U1", ".subckt REG GND IN OUT EN\nr1 GND IN 1\n.ends REG"),
        ("U1", ".subckt REG GND A B\nr1 GND A 1\n.ends REG"),
        ("U1", ".subckt REG 1 2 3\nr1 1 2 1\n.ends REG"),
        ("Q1", ".subckt REG GND IN OUT\nr1 GND IN 1\n.ends REG"),
    ] {
        assert_eq!(bench.refused(bench.request(&[reference], text(model))).code, ErrorCode::PinsUnmatched, "{model}");
    }
}

#[test]
fn t_session_42_what_an_agent_must_not_add_leaves_everything_as_it_was() {
    let bench = Bench::new();
    bench.rig.repository.add_external("digital.lib", ".subckt GATE A B\nu1 inv A B\n.ends GATE\n");
    let base = bench.rig.base();
    let request =
        |source, base_revision| ModelRequest { actor: Actor::Agent, base_revision, ..bench.request(&["D1"], source) };
    let refused = |source, base| bench.refused(request(source, base));
    let error = refused(file("digital.lib"), base);
    assert_eq!((error.code, &error.details["line"]), (ErrorCode::ModelRefused, &json!(2)), "{error}");
    assert_eq!(error.details["model"], "GATE");
    assert_eq!(refused(file("../reg.lib"), base).code, ErrorCode::PathOutsideProject);
    assert_eq!(refused(file("missing.lib"), base).code, ErrorCode::NotFound);
    assert_eq!(refused(data_sheet("diode"), Some(0)).code, ErrorCode::StaleRevision);
    assert_eq!(refused(data_sheet("diode"), None).code, ErrorCode::InvalidArgs);
    let mut contradicting = values("diode");
    let DataSheet::Diode { forward_voltage, .. } = &mut contradicting else { panic!() };
    *forward_voltage = (-1.0).try_into().unwrap();
    let error = refused(ModelSource::DataSheet { name: None, values: contradicting }, base);
    assert_eq!(error.code, ErrorCode::InvalidArgs, "{error}");
}

#[test]
fn a_model_of_a_file_is_chosen_only_when_it_is_clear() {
    let bench = Bench::new();
    let both = format!("{REGULATOR}.subckt BIG GND IN OUT\nr1 GND IN 1\n.ends BIG\n.subckt GATE A\nu1 A\n.ends GATE\n");
    let choose = |entry: Option<&str>| {
        let source = ModelSource::Text { text: both.clone(), entry: entry.map(Into::into), values: BTreeMap::new() };
        bench.request(&["U1"], source)
    };
    let error = bench.refused(choose(None));
    assert_eq!(
        (error.code, &error.details),
        (ErrorCode::InvalidArgs, &json!({ "field": "entry", "models": ["REG", "BIG"] }))
    );
    assert_eq!(bench.refused(choose(Some("gate"))).code, ErrorCode::ModelRefused);
    assert_eq!(bench.refused(choose(Some("other"))).code, ErrorCode::NotFound);
    assert_eq!(bench.refused(bench.request(&["U1"], text("nothing"))).code, ErrorCode::ModelRefused);
    let bad = ModelSource::Text {
        text: ".subckt GATE A\nu1 A\n.ends".into(),
        entry: Some("REG".into()),
        values: BTreeMap::new(),
    };
    let error = bench.refused(bench.request(&["U1"], bad));
    assert_eq!((error.code, &*error.message), (ErrorCode::NotFound, "there is no simulation model REG in it"));
    assert_eq!(bench.refused(bench.request(&[], text(REGULATOR))).code, ErrorCode::InvalidArgs);
    bench.rig.session.give_simulation_model(choose(Some("big"))).unwrap();
    assert_eq!(bench.models()[0].name, "BIG", "as the file writes it");
}

#[test]
fn t_seam_63_the_good_model_of_a_file_is_used_and_the_bad_one_is_listed() {
    let bench = Bench::new();
    let two = format!(".tran 1u 1m\n{REGULATOR}.subckt GATE A\nu1 A\n.ends GATE\n");
    bench.rig.repository.add_external("two.lib", two);
    let seen = bench.rig.session.models_in_file(Actor::User, "two.lib".as_ref()).unwrap();
    assert_eq!((&*seen.models[0].name, &seen.models[0].pins[..]), ("REG", &["GND", "IN", "OUT"].map(String::from)[..]));
    let given = bench.give(&["U1"], file("two.lib")).unwrap();
    assert_eq!(bench.models()[0].name, "REG");
    let [refused] = &given.refused[..] else { panic!("{given:?}") };
    assert_eq!((refused.model.as_deref(), refused.line), (Some("GATE"), Some(7)));
    assert_eq!((&seen.refused, &seen.left_out), (&given.refused, &given.left_out));
    assert_eq!((given.left_out[0].line, &*given.left_out[0].statement), (1, ".tran 1u 1m"));
    assert_eq!(seen.models[0].notes, ["made by somebody"]);
}

#[test]
fn t_session_45_a_number_that_a_model_needs_is_kept_with_it() {
    let bench = Bench::new();
    let adjustable = ".subckt REG GND IN OUT params: gain=1\ne1 OUT GND IN GND {v_out}\n.ends REG";
    let request = |values: Value| {
        let values = serde_json::from_value(values).unwrap();
        bench.request(&["U1"], ModelSource::Text { text: adjustable.into(), entry: None, values })
    };
    let error = bench.refused(request(json!({})));
    assert_eq!((error.code, &error.details["needs"]), (ErrorCode::ModelRefused, &json!(["v_out"])));
    let error = bench.refused(request(json!({ "v_out": 3.3, "size": 1 })));
    assert_eq!((error.code, &error.details["field"]), (ErrorCode::InvalidArgs, &json!("values.size")));
    assert!(
        serde_json::from_value::<BTreeMap<String, allsmith_electronics_model::Quantity>>(json!({ "v_out": "3V3" }))
            .is_err()
    );

    bench.rig.session.give_simulation_model(request(json!({ "V_OUT": 3.3, "gain": 2 }))).unwrap();
    bench.rig.session.save().unwrap();
    let opened = Rig::reopen(HostMode::App, Arc::clone(&bench.rig.repository)).unwrap();
    let model = opened.session.snapshot().project.simulation_models[0].clone();
    let values = model.behavior.text().unwrap().values.iter();
    let values: Vec<_> = values.map(|(name, value)| (name.as_str(), value.get())).collect();
    assert_eq!(values, [("gain", 2.0), ("v_out", 3.3)]);
}

#[test]
fn no_text_gets_into_a_project_that_the_reader_has_not_put_together() {
    let bench = Bench::new();
    let add = |model: SimulationModel| {
        bench.rig.user(vec![Command::AddSimulationModel { simulation_model: Arc::new(model) }])
    };
    let good = || {
        model_from_file("REG", &["GND", "IN", "OUT"], &[".subckt REG GND IN OUT", "e1 OUT GND IN GND 1", ".ends REG"])
    };
    let with = |change: &dyn Fn(&mut ModelText)| {
        let mut model = good();
        let Behavior::File(text) = &mut model.behavior else { panic!() };
        change(text);
        model
    };
    for bad in [
        with(&|text| text.lines.push(".control".into())),
        with(&|text| text.lines.insert(1, "u1 IN OUT".into())),
        with(&|text| text.lines.insert(1, "  r1 IN OUT 1".into())),
        with(&|text| text.entry = "OTHER".into()),
        with(&|text| text.pins.swap(0, 1)),
        with(&|text| text.lines[1] = "e1 OUT GND IN GND {v_out}".into()),
    ] {
        let before = bench.rig.fingerprint();
        assert_eq!(code(add(bad.clone())), ErrorCode::ModelRefused, "{bad:?}");
        assert_eq!(bench.rig.fingerprint(), before);
    }
    add(good()).unwrap();
    let id = bench.models()[0].id;
    let edit = CircuitEdit::SetSimulation {
        components: vec![bench.sample.id_of("U1")],
        simulation: Some(ComponentSimulation::Model {
            model: id,
            copies: vec![[("IN".to_owned(), "3".to_owned())].into()],
        }),
    };
    bench.rig.user(vec![Command::EditCircuit { circuit: bench.sample.circuit.id, edits: vec![edit] }]).unwrap();
}

#[test]
fn t_session_44_a_part_whose_model_is_refused_comes_without_it_and_the_reason_is_listed() {
    let bench = Bench::new();
    let library = &bench.rig.library;
    let [sound, refused] = ["Sound", "Refused"].map(|name| {
        let source = LibraryRef::new("Diodes", name);
        library.replace_symbol(Symbol { name: name.into(), source: Some(source.clone()), ..diode() });
        source
    });
    let lines = [".subckt DSOUND A K", "D1 A K DM", ".model DM D", ".ends DSOUND"];
    let model = model_from_file("DSOUND", &["A", "K"], &lines);
    let copies = vec![ModelCopy::from([("A", "2"), ("K", "1")].map(|(pin, number)| (pin.into(), number.into())))];
    let known = PartModel { model: model.clone(), copies: copies.clone() };
    library.add_simulation(sound.clone(), PartSimulation { model: Some(known), left_out: vec![] });
    let reason = LeftOut { file: "diodes.lib".into(), what: "a model for noise".into(), count: 1, line: 7 };
    library.add_simulation(refused.clone(), PartSimulation { model: None, left_out: vec![reason.clone()] });

    let new = |symbol: &LibraryRef| NewComponent {
        symbol: symbol.clone(),
        reference: None,
        value: None,
        footprint: None,
        unit: 1,
        page: None,
        at: None,
        turn: Default::default(),
        mirrored: false,
    };
    let components = vec![new(&sound), new(&refused), new(&sound)];
    let steps = vec![CircuitStep::AddComponents { components }];
    let circuit = bench.sample.circuit.id;
    let request = DraftRequest { actor: Actor::User, base_revision: None, circuit, steps, label: None };
    let before = bench.rig.session.snapshot();
    let outcome = bench.rig.session.draft(request).unwrap();
    assert_eq!((outcome.revision, outcome.left_out), (before.revision + 1, vec![reason]));
    let [copy] = &bench.models()[..] else { panic!("one model") };
    assert_eq!((&copy.name, &copy.behavior), (&model.name, &model.behavior));
    let given = Some(ComponentSimulation::Model { model: copy.id, copies });
    assert_eq!(["D4", "D5", "D6"].map(|reference| bench.simulation(reference)), [given.clone(), None, given]);

    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.rig.session.snapshot().project, before.project);
}
