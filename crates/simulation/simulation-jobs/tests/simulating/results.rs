//! T-SIMJOB-04 to T-SIMJOB-09: what stays of simulations, and for whom.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    CircuitEdit, Component, ComponentSimulation, Details, Label, LabelId, Measurand, NetName, Page, PinKind, PinRow,
    Place, Point, SavedSetup, SymbolEdit, TestSetup, Turn, Variation, Wire, WireId, matching_pins,
    testing::{
        Sample,
        simulating::{diode, models_from_values},
    },
};
use allsmith_ids::{ComponentId, PageId, TestSetupId};
use allsmith_session::{Actor, ChangeRequest, ErrorCode};
use allsmith_simulation_jobs::{JobState, Setup, SimulationJobs, SimulationReport, SimulationResults};
use allsmith_simulator_client::{
    Run, SimulatorError, SimulatorProgram,
    testing::{FakeSimulator, at_rest as found},
};
use serde_json::{Value, json};

use crate::bench::{Bench, at_rest, quantity, sample, supply};

fn save(bench: &Bench, setup: TestSetup) -> TestSetupId {
    let id = TestSetupId::new();
    let test_setup = SavedSetup { id, name: "Supply".into(), setup, shown: Vec::new() };
    bench.change(vec![CircuitEdit::SetTestSetup { test_setup }]);
    id
}

fn simulate(bench: &Bench, actor: Actor, setup: TestSetupId) -> SimulationReport {
    bench.wait(bench.start_with(actor, Setup::Saved(setup)).unwrap().job)
}

fn results(bench: &Bench, setup: TestSetupId) -> SimulationResults {
    bench.jobs.results(bench.circuit, setup).unwrap()
}

const NOTHING: SimulationResults = SimulationResults { latest: None, before: None, is_outdated: false };

#[test]
fn t_simjob_04_user_and_agents_get_the_same_result_of_a_saved_test_setup() {
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let setup = save(&bench, at_rest());
    assert_eq!(results(&bench, setup), NOTHING);
    for actor in [Actor::Agent, Actor::User] {
        let end = simulate(&bench, actor, setup);
        assert_eq!((end.actor, end.test_setup), (actor, Some(setup)));
        assert_eq!(results(&bench, setup).latest, Some(end));
    }
    let unknown = bench.jobs.results(bench.circuit, TestSetupId::new()).unwrap_err();
    assert_eq!(unknown.code, ErrorCode::NotFound);
    assert_eq!(bench.start_with(Actor::User, Setup::Saved(TestSetupId::new())).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn t_simjob_05_a_result_of_a_test_setup_that_was_sent_along_is_found_by_its_job_only() {
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let setup = save(&bench, at_rest());
    let sent = bench.simulate(at_rest());
    assert_eq!(sent.test_setup, None);
    assert_eq!(results(&bench, setup), NOTHING, "it is the same setup, but was not saved");
    assert_eq!(bench.wait(sent.job), sent);
    let saved = simulate(&bench, Actor::User, setup);
    bench.simulate(at_rest());
    assert_eq!(results(&bench, setup), SimulationResults { latest: Some(saved), ..NOTHING });
}

#[test]
fn t_simjob_06_a_result_is_outdated_when_a_simulation_would_bring_another_one() {
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let setup = save(&bench, at_rest());
    let other = save(&bench, at_rest());
    simulate(&bench, Actor::User, setup);
    let is_outdated = || results(&bench, setup).is_outdated;
    assert!(!is_outdated());

    let circuit = Arc::clone(&bench.session.view().circuit(bench.circuit).unwrap().circuit);
    let [resistor, capacitor, controller] = [0, 1, 2].map(|index| Component::clone(&circuit.components[index]));
    let named = |of: &Component, reference: &str, value: &str| {
        let Component { footprint, fitted, presence, fields, .. } = of.clone();
        let details = Details { reference: reference.into(), value: value.into(), footprint, fitted, presence, fields };
        CircuitEdit::SetDetails { component: of.id, details }
    };
    let saved = |id, name: &str, setup: TestSetup| CircuitEdit::SetTestSetup {
        test_setup: SavedSetup { id, name: name.into(), setup, shown: Vec::new() },
    };
    let elsewhere = |component: &Component| {
        let mut units = component.units.clone();
        units[0].at.y -= 50_800_000;
        units
    };
    let moved = CircuitEdit::SetUnits { component: resistor.id, units: elsewhere(&resistor) };
    let units = elsewhere(&controller);
    let one_more = Component { id: ComponentId::new(), reference: "U2".into(), units, ..controller.clone() };
    let supplied = |volts| TestSetup { sources: vec![supply("supply", "VIN", None, volts)], ..at_rest() };
    let mut limited = at_rest();
    limited.measurements[0].at_least = Some(quantity(4.0));
    let left_out = Some(ComponentSimulation::LeftOut);

    for (edit, expected, what) in [
        (moved, false, "a moved symbol"),
        (CircuitEdit::AddPage { page: Page::new(PageId::new(), "Second") }, false, "another page"),
        (named(&resistor, "R7", "1k"), false, "another reference"),
        (named(&controller, "U7", ""), true, "another reference of a part that is left out"),
        (saved(other, "Other", supplied(3.3)), false, "another test setup"),
        (saved(setup, "Another name", at_rest()), false, "another name of the test setup"),
        (named(&resistor, "R1", "2k"), true, "another value"),
        (saved(setup, "Supply", supplied(3.3)), true, "another supply"),
        (saved(setup, "Supply", limited), true, "another limit"),
        (CircuitEdit::SetSimulation { components: vec![capacitor.id], simulation: left_out }, true, "no model"),
        (
            CircuitEdit::RenameNet { from: NetName::new("OUT"), to: NetName::new("FILTERED"), joins: false },
            true,
            "the curve has the net's old name",
        ),
        (CircuitEdit::AddComponent { component: one_more }, true, "one more part is missing in it"),
        (CircuitEdit::DeleteTestSetup { test_setup: other }, false, "another test setup is gone"),
    ] {
        bench.change(vec![edit]);
        assert_eq!(is_outdated(), expected, "{what}");
        bench.session.undo(Actor::User, None).unwrap();
        assert!(!is_outdated(), "{what}, undone");
    }

    bench.change(vec![CircuitEdit::Delete {
        components: vec![resistor.id, capacitor.id],
        wires: Vec::new(),
        labels: Vec::new(),
        supplies: Vec::new(),
        texts: Vec::new(),
    }]);
    assert!(is_outdated(), "now there is nothing to simulate");
}

/// The LED `D1` from `OUT` to `GND` besides what the sample has.
fn with_led() -> Sample {
    let mut sample = sample();
    sample.symbols.push(Arc::new(diode()));
    let mut sample = sample.with("D", &["D1"]).connect("OUT", &[("D1", "2")]).connect("GND", &[("D1", "1")]);
    let model = models_from_values().into_iter().find(|model| model.name == "led").unwrap();
    let copies = matching_pins(&model, &diode()).unwrap();
    let component = Arc::make_mut(sample.circuit.components.last_mut().unwrap());
    component.value = "Red".into();
    component.simulation = Some(ComponentSimulation::given(model.id, copies));
    sample.simulation_models.push(Arc::new(model));
    sample
}

#[test]
fn t_simjob_06_a_result_is_outdated_when_a_part_with_a_model_gets_another_value_or_its_model_again() {
    let sample = with_led();
    let led = Component::clone(sample.circuit.by_reference("D1").unwrap());
    let bench = Bench::with(sample, Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let setup = save(&bench, at_rest());
    let set_value = |value: &str| {
        let details = Details { value: value.into(), ..led.details() };
        bench.change(vec![CircuitEdit::SetDetails { component: led.id, details }]);
    };
    let is_outdated = || results(&bench, setup).is_outdated;
    // For which value the model was chosen, and which one the part has.
    let rests_on = || {
        let old = simulate(&bench, Actor::User, setup).rests_on.old_models.into_iter();
        old.map(|old| (old.part.reference, old.for_value, old.value)).collect::<Vec<_>>()
    };
    let named = |value: &str| vec![("D1".to_owned(), "Red".to_owned(), value.to_owned())];

    assert_eq!(rests_on(), []);
    set_value("Blue");
    assert!(is_outdated(), "it says nothing about the model of a red one");
    assert_eq!(rests_on(), named("Blue"));
    assert!(!is_outdated());
    set_value("Green");
    assert!(is_outdated(), "it tells of a blue one");
    assert_eq!(rests_on(), named("Green"));
    bench.change(vec![CircuitEdit::SetSimulation { components: vec![led.id], simulation: led.simulation.clone() }]);
    assert!(is_outdated(), "it doubts a model that is meant");
    assert_eq!(rests_on(), []);
    assert!(!is_outdated());
}

#[test]
fn t_simjob_06_a_result_is_outdated_when_a_part_that_it_names_gets_another_reference() {
    let bench = Bench::with(with_led(), Arc::new(SimulatorProgram::beside_current_exe().unwrap()));
    let rename = |from: &str, to: &str| {
        let circuit = Arc::clone(&bench.session.view().circuit(bench.circuit).unwrap().circuit);
        let Component { id, value, footprint, fitted, presence, fields, .. } =
            Component::clone(circuit.by_reference(from).unwrap());
        let details = Details { reference: to.into(), value, footprint, fitted, presence, fields };
        bench.change(vec![CircuitEdit::SetDetails { component: id, details }]);
    };
    fn varied(variation: Value) -> Option<Variation> {
        serde_json::from_value(variation).unwrap()
    }

    type Change = fn(&mut TestSetup);
    let cases: [(&str, Change, &[&str]); 4] = [
        ("only a voltage", |_| {}, &["D1"]),
        (
            "a current and a power",
            |setup| {
                setup.currents = vec!["R1.1".into()];
                setup.measurements[0].of = Measurand::Power("C1".into());
            },
            &["C1", "D1", "R1"],
        ),
        (
            "a sweep",
            |setup| {
                let of = json!({ "component": "R1" });
                setup.variation = varied(json!({ "type": "sweep", "of": of, "values": { "list": [2000] } }));
            },
            &["D1", "R1"],
        ),
        (
            "tolerances",
            |setup| {
                let way = json!({ "type": "random", "runs": 1, "starting_number": 1 });
                setup.variation = varied(json!({ "type": "tolerances", "way": way, "of": { "resistors": 1 } }));
            },
            &["D1", "R1"],
        ),
    ];
    for (what, change, named) in cases {
        let mut setup = at_rest();
        change(&mut setup);
        let id = save(&bench, setup);
        let end = simulate(&bench, Actor::User, id);
        assert!(matches!(end.state, JobState::Done { .. }), "{what}: {end:?}");
        for part in ["C1", "D1", "R1"] {
            rename(part, "X1");
            assert_eq!(results(&bench, id).is_outdated, named.contains(&part), "{what}, {part}");
            bench.session.undo(Actor::User, None).unwrap();
            assert!(!results(&bench, id).is_outdated, "{what}, {part} again");
        }
    }
}

#[test]
fn t_elec_22_a_saved_test_setup_says_what_is_missing_until_it_is_back() {
    let bench = Bench::new(Arc::new(FakeSimulator::new(|_, _| {
        Err(SimulatorError::Failed { reason: "it was asked to simulate".into(), log: String::new() })
    })));
    let circuit = Arc::clone(&bench.session.view().circuit(bench.circuit).unwrap().circuit);
    let [resistor, _, controller] = [0, 1, 2].map(|index| &circuit.components[index]);
    // The free pin 4 of the controller ends there.
    let [from, to] = [-7_620, -12_700].map(|x| controller.units[0].at + Point::um(x, 0));
    let wire = Wire { id: WireId::new(), from, to };
    let label = Label { id: LabelId::new(), net: "TAP".into(), at: to, turn: Turn::None };
    let drawn = |wires, labels| CircuitEdit::Draw {
        page: circuit.pages[0].id,
        wires,
        labels,
        supplies: Vec::new(),
        texts: Vec::new(),
    };
    let without = |components, wires, labels| CircuitEdit::Delete {
        components,
        wires,
        labels,
        supplies: Vec::new(),
        texts: Vec::new(),
    };
    bench.change(vec![drawn(vec![wire], vec![label.clone()])]);

    let measured_at = |plus: Place| {
        let mut setup = at_rest();
        setup.measurements[0].of = Measurand::Voltage { plus, minus: None };
        save(&bench, setup)
    };
    let supplied = save(&bench, at_rest());
    let (at_pin, at_tap) = (measured_at(Place::Pin("U1.3".into())), measured_at(Place::Net("TAP".into())));
    let start = |setup| bench.start_with(Actor::User, Setup::Saved(setup));
    let measured = "measurements[0].of.voltage.plus";
    for (edit, setup, field, reason) in [
        (without(vec![resistor.id], vec![], vec![]), supplied, "sources[0].plus", "the circuit has no net VIN"),
        (without(vec![controller.id], vec![], vec![]), at_pin, measured, "the circuit has no component U1"),
        (without(vec![], vec![wire.id], vec![label.id]), at_tap, measured, "the circuit has no net TAP"),
    ] {
        bench.change(vec![edit]);
        let refused = start(setup).unwrap_err();
        assert_eq!((refused.code, &refused.details["field"]), (ErrorCode::SetupInvalid, &json!(field)));
        assert!(refused.message.contains(reason), "{refused}");
        bench.session.undo(Actor::User, None).unwrap();
        assert!(start(setup).is_ok(), "{reason}, undone");
    }

    let symbol = controller.symbol;
    let pin = PinRow { number: "9".into(), name: "SDA".into(), kind: PinKind::Bidirectional };
    let commands = vec![Command::EditSymbol { symbol, edits: vec![SymbolEdit::SetPin { number: "3".into(), pin }] }];
    bench.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    assert!(start(at_pin).is_ok(), "the test setup follows the number of its pin");
}

#[test]
fn t_simjob_08_the_result_before_stays_and_a_failure_replaces_nothing() {
    let volts = AtomicUsize::new(0);
    let bench = Bench::new(Arc::new(FakeSimulator::new(move |_, _| match volts.fetch_add(1, Ordering::Relaxed) {
        2 => Err(SimulatorError::Failed { reason: "it crashed".into(), log: String::new() }),
        round => Ok(Run { result: Some(found(&[round as f64, 5.0])), log: String::new() }),
    })));
    let setup = save(&bench, at_rest());
    let first = simulate(&bench, Actor::User, setup);
    let second = simulate(&bench, Actor::User, setup);
    let both = SimulationResults { latest: Some(second.clone()), before: Some(first.clone()), is_outdated: false };
    assert_eq!(results(&bench, setup), both);

    let failed = simulate(&bench, Actor::User, setup);
    assert!(matches!(failed.state, JobState::Failed { .. }));
    assert_eq!(results(&bench, setup), both);

    let last = simulate(&bench, Actor::User, setup);
    let expected = SimulationResults { latest: Some(last), before: Some(second), is_outdated: false };
    assert_eq!(results(&bench, setup), expected);
    let gone = bench.jobs.curves(first.job, &Default::default()).unwrap_err();
    assert!(gone.code == ErrorCode::NotFound && gone.message.contains("simulate again"), "{gone}");
}

#[test]
fn t_simjob_09_closing_a_project_ends_its_simulations_and_forgets_their_results() {
    let simulator = Arc::new(FakeSimulator::endless());
    let bench = Bench::new(simulator.clone());
    let setup = save(&bench, at_rest());
    let running = bench.start_with(Actor::User, Setup::Saved(setup)).unwrap();
    let waiting = bench.start_with(Actor::Agent, Setup::Saved(setup)).unwrap();
    let heard = Arc::clone(&bench.heard);
    let Bench { jobs, session, circuit, .. } = bench;
    drop::<SimulationJobs>(jobs);
    assert_eq!(Arc::strong_count(&simulator), 1, "no thread uses it any more");
    let last = |job| heard.lock().unwrap().iter().rfind(|report| report.job == job).unwrap().state.clone();
    for job in [running.job, waiting.job] {
        assert!(matches!(last(job), JobState::Stopped { .. }));
    }
    let opened_again = SimulationJobs::new(session, simulator, |_| {});
    assert_eq!(opened_again.results(circuit, setup).unwrap(), NOTHING);
    assert_eq!(opened_again.curves(running.job, &Default::default()).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn the_listener_hears_of_every_step_in_its_order_and_before_anybody_else() {
    let bench = Bench::new(Arc::new(FakeSimulator::at_rest(&[4.5, 5.0])));
    let started = bench.start(at_rest()).unwrap();
    let second = bench.start(at_rest()).unwrap();
    let ends = [bench.wait(started.job), bench.wait(second.job)];
    let heard = bench.heard.lock().unwrap();
    for (first, end) in [(started, &ends[0]), (second, &ends[1])] {
        let steps: Vec<_> = heard.iter().filter(|report| report.job == first.job).collect();
        assert!(matches!(first.state, JobState::Running | JobState::Waiting));
        assert!(steps[0].state == JobState::Running || steps[0].state == JobState::Waiting && steps.len() == 3);
        assert_eq!((steps[steps.len() - 2].state.clone(), steps[steps.len() - 1]), (JobState::Running, end));
    }
}
