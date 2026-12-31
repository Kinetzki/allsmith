//! Parts on their way from a project into the user's own library.

use std::{path::Path, sync::Arc};

use allsmith_doc_model::{CircuitId, Command, SymbolId};
use allsmith_electronics_model::{
    Circuit, CircuitEdit, ComponentSimulation, Details, Footprint, LibraryRef, ModelCopy, SimulationModel, Symbol,
    testing::{
        Sample, chip,
        simulating::{diode, model_from_file},
    },
};
use allsmith_kicad_format::LeftOut;
use allsmith_part_library::{KicadShapes, Library, PartKind, PartLibrary, PartSimulation, PartSource, Places, Query};
use allsmith_project_store::ProjectRepository as _;
use allsmith_session::{
    Actor, AddedParts, ChangeOutcome, ChangeRequest, CircuitStep, DraftRequest, ErrorCode, HostMode, NewComponent,
    ProjectPart, Session, SessionDeps,
    testing::{FakeKernel, MemoryRepository, samples::electronics},
};

use crate::{
    common::{Rig, code},
    own_shapes::{Bench, SWITCH},
};

const SYMBOL: &str = r#"(kicad_symbol_lib (version 20251024) (symbol "Clip" (property "Reference" "X")
(property "Value" "Clip") (property "Footprint" "Own:Clip")
(symbol "Clip_1_1" (pin passive line (at 0 0 0) (length 2.54) (name "A") (number "1")))))"#;
const FOOTPRINT: &str = r#"(footprint "Clip" (version 20260206) (layer "F.Cu")
(pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu" "F.Mask")))"#;

/// A project with a symbol and a footprint that no library has.
fn with_clip() -> (Rig, ProjectPart) {
    let rig = Rig::app();
    for (file, text) in [("clip.kicad_mod", FOOTPRINT), ("clip.kicad_sym", SYMBOL)] {
        rig.repository.add_external(file, text);
        rig.session.import_parts(Actor::User, None, Path::new(file)).unwrap();
    }
    let symbol = rig.session.snapshot().project.symbols[0].id;
    (rig, ProjectPart::Symbol { symbol })
}

fn other_project(library: Arc<dyn Library>) -> Session {
    let (kernel, repository) = (Arc::new(FakeKernel::new()), Arc::new(MemoryRepository::new()));
    Session::open(SessionDeps { kernel, repository, library }, HostMode::App).unwrap()
}

/// `D1` and `D2` have the same model, and `D3` has another one, which `R1` has as well. `D4` is left out on purpose, and
/// about `D5` nobody has said anything. The footprint of `D3` and `D4` comes from a library that is not here.
fn diodes() -> Sample {
    let mut sample = Sample::new();
    sample.symbols.push(Arc::new(diode()));
    let foreign = Footprint { source: Some(LibraryRef::new("Elsewhere", "SOD-323")), ..chip("SOD-323") };
    let foreign_footprint = foreign.id;
    sample.footprints.push(Arc::new(foreign));
    let mut sample = sample.with("D", &["D1", "D2", "D3", "D4", "D5"]).with("R", &["R1"]);
    sample.simulation_models = ["BAT54", "1N4148"].map(|name| Arc::new(model(name))).to_vec();
    let [schottky, usual] = [0, 1].map(|index| Some(given(&sample.simulation_models[index], ["2", "1"])));
    let known = [
        ("BAT54", schottky.clone()),
        ("BAT54", schottky),
        ("1N4148", usual.clone()),
        ("BAS16", Some(ComponentSimulation::LeftOut)),
        ("", None),
        ("1k", usual),
    ];
    for (component, (value, simulation)) in sample.circuit.components.iter_mut().zip(known) {
        let component = Arc::make_mut(component);
        (component.value, component.simulation) = (value.into(), simulation);
        if ["1N4148", "BAS16"].contains(&value) {
            component.footprint = Some(foreign_footprint);
        }
    }
    sample
}

fn with_diodes() -> (Rig, Sample) {
    let (rig, sample) = (Rig::app(), diodes());
    rig.user(electronics(&sample, sample.board())).unwrap();
    (rig, sample)
}

fn model(name: &str) -> SimulationModel {
    let (first, last) = (format!(".subckt {name} A K"), format!(".ends {name}"));
    model_from_file(name, &["A", "K"], &[&first, "D1 A K DM", ".model DM D", &last])
}

/// `pins` are those of the component that are the anode and the cathode.
fn given(model: &SimulationModel, pins: [&str; 2]) -> ComponentSimulation {
    let copy = ["A", "K"].into_iter().zip(pins).map(|(pin, number)| (pin.to_owned(), number.to_owned()));
    ComponentSimulation::given(model.id, vec![ModelCopy::from_iter(copy)])
}

fn simulate(rig: &Rig, sample: &Sample, reference: &str, simulation: Option<ComponentSimulation>) {
    let edit = CircuitEdit::SetSimulation { components: vec![sample.id_of(reference)], simulation };
    rig.user(vec![Command::EditCircuit { circuit: sample.circuit.id, edits: vec![edit] }]).unwrap();
}

fn set_value(rig: &Rig, sample: &Sample, reference: &str, value: &str) {
    let component = sample.id_of(reference);
    let before = rig.session.snapshot().project.circuits[0].component(component).unwrap().details();
    let edit = CircuitEdit::SetDetails { component, details: Details { value: value.into(), ..before } };
    rig.user(vec![Command::EditCircuit { circuit: sample.circuit.id, edits: vec![edit] }]).unwrap();
}

fn component(sample: &Sample, reference: &str) -> ProjectPart {
    ProjectPart::Component { circuit: sample.circuit.id, component: sample.id_of(reference) }
}

/// Places a part as somebody does who has found it in the library.
fn place(session: &Session, circuit: CircuitId, symbol: &LibraryRef) -> ChangeOutcome {
    place_as(session, circuit, symbol, None)
}

fn place_as(session: &Session, circuit: CircuitId, symbol: &LibraryRef, value: Option<&str>) -> ChangeOutcome {
    let new = NewComponent {
        symbol: symbol.clone(),
        reference: None,
        value: value.map(str::to_owned),
        footprint: None,
        unit: 1,
        page: None,
        at: None,
        turn: Default::default(),
        mirrored: false,
    };
    let steps = vec![CircuitStep::AddComponents { components: vec![new] }];
    session.draft(DraftRequest { actor: Actor::User, base_revision: None, circuit, steps, label: None }).unwrap()
}

#[test]
fn t_lib_03_another_project_finds_a_part_that_was_added() {
    let (rig, clip) = with_clip();
    let other = other_project(rig.library.clone());
    let name = LibraryRef::own("Clip");
    assert!(other.view().electronic_parts().symbol(&name).is_err());

    let before = rig.session.snapshot();
    let added = rig.session.add_to_library(Actor::User, clip, false).unwrap();
    assert_eq!(added.names, [name.clone(), name.clone()], "the symbol and the footprint that it proposes");
    assert_eq!(other.view().electronic_parts().symbol(&name).unwrap().footprint, Some(name.clone()));
    assert_eq!(other.view().electronic_parts().footprint(&name).unwrap().pads.len(), 1);
    assert_eq!(rig.session.snapshot().revision, before.revision, "the project stays as it is");
}

#[test]
fn t_lib_03_a_part_that_is_there_is_replaced_only_when_asked() {
    let (rig, clip) = with_clip();
    let name = LibraryRef::own("Clip");
    let older = rig.session.view().electronic_parts().symbol(&name).unwrap();
    rig.library.replace_symbol(Symbol { description: "older".into(), ..older });
    let refused = rig.session.add_to_library(Actor::User, clip, false).unwrap_err();
    assert_eq!(refused.code, ErrorCode::FileExists);
    assert!(refused.message.contains("Own:Clip"), "{refused}");
    assert_eq!(rig.library.symbol(&name).unwrap().description, "older");
    assert!(rig.library.footprint(&name).is_err(), "nothing is added when the symbol is refused");
    rig.session.add_to_library(Actor::User, clip, true).unwrap();
    assert_eq!(rig.library.symbol(&name).unwrap().description, "");
}

#[test]
fn t_lib_07_an_agent_reads_the_own_library_and_adds_to_it_but_replaces_nothing() {
    let (rig, clip) = with_clip();
    let name = LibraryRef::own("Clip");
    rig.session.admit_agents(false);
    assert_eq!(code(rig.session.add_to_library(Actor::Agent, clip, false)), ErrorCode::Cancelled);
    assert!(rig.library.symbol(&name).is_err());
    rig.session.admit_agents(true);
    assert_eq!(rig.session.add_to_library(Actor::Agent, clip, false).unwrap().names, [name.clone(), name.clone()]);
    let older = Symbol { description: "older".into(), ..rig.library.symbol(&name).unwrap() };
    rig.library.replace_symbol(older);
    for (replace, refused) in [(false, ErrorCode::FileExists), (true, ErrorCode::NotAllowed)] {
        assert_eq!(code(rig.session.add_to_library(Actor::Agent, clip, replace)), refused);
        assert_eq!(rig.library.symbol(&name).unwrap().description, "older");
    }
    let other = other_project(rig.library.clone());
    let query = Query { kind: PartKind::Symbol, text: "clip".into(), page: 0 };
    assert_eq!(other.view().electronic_parts().search(&query).unwrap().entries[0].name, LibraryRef::own("Clip"));
}

#[test]
fn t_session_43_a_component_is_the_same_part_in_another_project_however_often_it_is_used_there() {
    let (rig, sample) = with_diodes();
    let before = rig.session.snapshot();
    let name = LibraryRef::own("BAT54");
    let added = rig.session.add_to_library(Actor::User, component(&sample, "D1"), false).unwrap();
    let simulation_model = Some("BAT54".into());
    assert_eq!(added, AddedParts { names: vec![name.clone()], simulation_model, ..AddedParts::default() });
    assert_eq!(rig.session.snapshot().revision, before.revision, "the project stays as it is");

    let other = other_project(rig.library.clone());
    let circuit = Circuit::new(CircuitId::new(), "Main", sample.circuit.pages.clone());
    let id = circuit.id;
    let commands = vec![Command::AddCircuit { circuit: Arc::new(circuit) }];
    other.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    // The second time, the project has its own copy of the symbol.
    for _ in 0..2 {
        assert_eq!(place(&other, id, &name).left_out, []);
    }
    let project = &other.snapshot().project;
    let [model] = &project.simulation_models[..] else { panic!("one model for both") };
    assert_eq!(model.behavior, sample.simulation_models[0].behavior);
    assert_eq!(project.circuits[0].components.len(), 2);
    for component in &project.circuits[0].components {
        let footprint = project.catalog().footprint(component.footprint.unwrap()).unwrap();
        assert_eq!((&*component.value, &footprint.name), ("BAT54", &sample.footprint("R_0603").name));
        assert_eq!(component.simulation, Some(given(model, ["2", "1"])));
    }
}

#[test]
fn t_session_43_a_component_brings_a_model_only_if_it_has_one() {
    let (rig, sample) = with_diodes();
    let add = |reference| rig.session.add_to_library(Actor::User, component(&sample, reference), false).unwrap();
    assert_eq!(add("D3").simulation_model.as_deref(), Some("1N4148"));
    // Without a value of its own, a component is the symbol.
    for (reference, name) in [("D4", "BAS16"), ("D5", "D")] {
        let name = LibraryRef::own(name);
        assert_eq!(add(reference), AddedParts { names: vec![name.clone()], ..AddedParts::default() });
        let (symbol, simulation) = (rig.library.symbol(&name).unwrap(), rig.library.simulation(&name).unwrap());
        assert_eq!((&symbol.value, simulation), (&name.name, PartSimulation::default()), "{reference}");
    }
    let gone = ProjectPart::Component { circuit: CircuitId::new(), component: sample.id_of("D1") };
    assert_eq!(code(rig.session.add_to_library(Actor::User, gone, false)), ErrorCode::NotFound);

    let (rig, _) = with_clip();
    let only_here = rig.session.view().electronic_parts().simulation(&LibraryRef::own("Clip"));
    assert_eq!(only_here, Ok(PartSimulation::default()), "a part that no library has");
}

#[test]
fn t_session_43_a_footprint_that_no_library_has_goes_along_and_replaces_none() {
    let (rig, sample) = with_diodes();
    let add = |reference, replace| {
        let added = rig.session.add_to_library(Actor::User, component(&sample, reference), replace).unwrap();
        let footprint = rig.library.symbol(&added.names[0]).unwrap().footprint.unwrap();
        (added.names[1..].to_vec(), footprint)
    };
    let (first, second) = (LibraryRef::own("SOD-323"), LibraryRef::own("SOD-323_2"));
    assert_eq!(add("D3", false), (vec![first.clone()], first.clone()));
    // Files of KiCad have no place for heights.
    rig.library.replace_footprint(Footprint { height: None, ..rig.library.footprint(&first).unwrap() });
    assert_eq!(add("D4", false), (vec![], first.clone()), "it is there already");

    let other = Footprint { pads: vec![], ..rig.library.footprint(&first).unwrap() };
    rig.library.replace_footprint(other.clone());
    assert_eq!(add("D3", true), (vec![second.clone()], second.clone()));
    assert_eq!(add("D4", true), (vec![], second));
    assert_eq!(rig.library.footprint(&first), Ok(other), "another one with this name");
}

fn of_bench(bench: &Bench, reference: &str) -> ProjectPart {
    let circuit = Arc::clone(&bench.rig.session.snapshot().project.circuits[0]);
    ProjectPart::Component { circuit: circuit.id, component: circuit.by_reference(reference).unwrap().id }
}

#[test]
fn t_lib_28_a_component_takes_its_shape_from_a_file_into_another_project() {
    let bench = Bench::new(Some("Resistor_SMD.3dshapes/R_0603.step"));
    let session = &bench.rig.session;
    let add = |replace| session.add_to_library(Actor::User, of_bench(&bench, "R1"), replace).unwrap().names;
    let kicads = add(false);
    assert_eq!(kicads.len(), 1, "its footprint is KiCad's");

    bench.add("R_0603", SWITCH).unwrap();
    let [symbol, footprint] = add(true).try_into().unwrap();
    assert_eq!((&symbol, &footprint), (&kicads[0], &LibraryRef::own("R_0603")));
    assert_eq!(add(true), std::slice::from_ref(&symbol), "the footprint is there already");

    let repository = Arc::new(MemoryRepository::new());
    let deps = SessionDeps {
        kernel: Arc::new(FakeKernel::new()),
        repository: repository.clone(),
        library: bench.rig.library.clone(),
    };
    let other = Session::open(deps, HostMode::App).unwrap();
    let circuit = Circuit::new(CircuitId::new(), "Main", Sample::new().circuit.pages);
    let id = circuit.id;
    let commands = vec![Command::AddCircuit { circuit: Arc::new(circuit) }];
    other.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    place(&other, id, &symbol);
    let models = other.snapshot().project.footprints[0].models.clone();
    let expected = bench.footprint("R_0603").models.clone();
    assert_eq!(models, expected, "with a copy of the file, its place and where it came from");
    assert_eq!(repository.imports(), [expected[1].copy.clone().unwrap()]);
}

#[test]
fn t_lib_28_a_footprint_with_another_shape_is_another_one() {
    let bench = Bench::new(None);
    let add = || bench.rig.session.add_to_library(Actor::User, of_bench(&bench, "R1"), true).unwrap().names;
    add();
    bench.add("R_0603", SWITCH).unwrap();
    assert_eq!(add()[1..], [LibraryRef::own("R_0603")]);
    bench.add("R_0603", SWITCH).unwrap();
    assert_eq!(add()[1..], [LibraryRef::own("R_0603_2")]);
    assert_eq!(bench.rig.library.footprint(&LibraryRef::own("R_0603")).unwrap().models.len(), 1, "it stays as it is");
}

#[test]
fn t_lib_28_a_shape_whose_copy_is_gone_keeps_its_footprint_out() {
    let bench = Bench::new(None);
    bench.add("R_0603", SWITCH).unwrap();
    bench.rig.repository.remove_import(&bench.rig.repository.imports()[0]).unwrap();
    let footprint = ProjectPart::Footprint { footprint: bench.footprint("R_0603").id };
    for part in [footprint, of_bench(&bench, "R1")] {
        assert_eq!(code(bench.rig.session.add_to_library(Actor::User, part, false)), ErrorCode::NotFound);
    }
    let query = Query { kind: PartKind::Footprint, text: "own".into(), page: 0 };
    assert_eq!(bench.rig.library.search(&query).unwrap().total, 0);
}

#[test]
fn t_session_43_components_with_the_same_footprint_share_one_file_in_the_users_folder() {
    let folder = tempfile::tempdir().unwrap();
    let (shipped, own) = (folder.path().join("missing"), Some(folder.path().to_owned()));
    let library = Arc::new(PartLibrary::new(Places { shipped, own, shapes: KicadShapes::installed_in(vec![]) }));
    let (session, sample) = (other_project(library.clone()), diodes());
    let commands = electronics(&sample, sample.board());
    session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    for (reference, names) in
        [("D1", &["BAT54", "R_0603"][..]), ("D3", &["1N4148", "SOD-323"]), ("D4", &["BAS16"]), ("D5", &["D"])]
    {
        let added = session.add_to_library(Actor::User, component(&sample, reference), false).unwrap().names;
        assert_eq!(added, names.iter().map(|name| LibraryRef::own(*name)).collect::<Vec<_>>());
    }
    let proposed = |name| library.symbol(&LibraryRef::own(name)).unwrap().footprint;
    assert_eq!(proposed("BAS16"), Some(LibraryRef::own("SOD-323")));
}

#[test]
fn t_session_43_a_symbol_takes_the_model_along_that_all_its_components_have() {
    let (rig, sample) = with_diodes();
    let (symbol, name) = (ProjectPart::Symbol { symbol: sample.symbol("D").id }, LibraryRef::own("D"));
    let add = || rig.session.add_to_library(Actor::User, symbol, true).unwrap();
    let kept = || rig.library.simulation(&name).unwrap().model;
    let differ = AddedParts { names: vec![name.clone()], models_differ: true, ..AddedParts::default() };
    assert_eq!((add(), kept()), (differ.clone(), None));

    simulate(&rig, &sample, "D3", None);
    let model = &sample.simulation_models[0];
    let clear = AddedParts { simulation_model: Some(model.name.clone()), models_differ: false, ..differ.clone() };
    assert_eq!(add(), clear);
    let ComponentSimulation::Model { copies, .. } = given(model, ["2", "1"]) else { unreachable!() };
    assert_eq!(kept().map(|kept| (kept.model.behavior, kept.copies)), Some((model.behavior.clone(), copies)));

    simulate(&rig, &sample, "D2", Some(given(model, ["1", "2"])));
    assert_eq!((add(), kept()), (differ, None), "the same model at other pins");

    let view = rig.session.view();
    let [shown, of_its_symbol] =
        [component(&sample, "D1"), symbol].map(|part| view.project_part_scene(part, 1).unwrap());
    assert_eq!(shown, of_its_symbol);
}

#[test]
fn t_session_43_an_agent_replaces_no_model_and_a_user_only_when_asked() {
    let (rig, sample) = with_diodes();
    let diode = component(&sample, "D1");
    let kept = || rig.library.simulation(&LibraryRef::own("BAT54")).unwrap().model.unwrap().model.name;
    rig.session.admit_agents(true);
    rig.session.add_to_library(Actor::Agent, diode, false).unwrap();
    assert_eq!(kept(), "BAT54");
    simulate(&rig, &sample, "D1", Some(given(&sample.simulation_models[1], ["2", "1"])));
    for (actor, replace, refused) in [
        (Actor::Agent, false, ErrorCode::FileExists),
        (Actor::Agent, true, ErrorCode::NotAllowed),
        (Actor::User, false, ErrorCode::FileExists),
    ] {
        assert_eq!(code(rig.session.add_to_library(actor, diode, replace)), refused);
        assert_eq!(kept(), "BAT54");
    }
    rig.session.add_to_library(Actor::User, diode, true).unwrap();
    assert_eq!(kept(), "1N4148");
}

#[test]
fn t_session_43_a_model_of_the_library_needs_the_pins_that_it_was_made_for() {
    let (rig, sample) = with_diodes();
    let name = LibraryRef::own("BAT54");
    rig.session.add_to_library(Actor::User, component(&sample, "D1"), false).unwrap();
    let mut corrected = Symbol { id: SymbolId::new(), name: "BAT54".into(), source: Some(name.clone()), ..diode() };
    corrected.units[0].pins[0].number = "3".into();
    rig.user(vec![Command::AddSymbol { symbol: Arc::new(corrected) }]).unwrap();
    let missing =
        LeftOut { file: "Own:BAT54".into(), what: "pin 1 for the simulation model BAT54".into(), count: 1, line: 0 };
    assert_eq!(place(&rig.session, sample.circuit.id, &name).left_out, [missing]);
    let project = &rig.session.snapshot().project;
    assert_eq!(project.circuits[0].by_reference("D6").unwrap().simulation, None);
}

#[test]
fn t_session_48_a_component_goes_without_a_model_of_another_value_until_it_is_said_to_fit() {
    let (rig, sample) = with_diodes();
    let (diode, name) = (component(&sample, "D1"), LibraryRef::own("SS34"));
    set_value(&rig, &sample, "D1", "SS34");
    let added = rig.session.add_to_library(Actor::User, diode, false).unwrap();
    let expected = AddedParts { names: vec![name.clone()], model_of_old_value: true, ..AddedParts::default() };
    assert_eq!(added, expected);
    assert_eq!(rig.library.simulation(&name), Ok(PartSimulation::default()));

    simulate(&rig, &sample, "D1", Some(given(&sample.simulation_models[0], ["2", "1"])));
    let added = rig.session.add_to_library(Actor::User, diode, true).unwrap();
    let simulation_model = Some("BAT54".into());
    assert_eq!(added, AddedParts { names: vec![name.clone()], simulation_model, ..AddedParts::default() });
    assert_eq!(rig.library.simulation(&name).unwrap().model.unwrap().model.name, "BAT54");
}

#[test]
fn t_session_48_a_symbol_goes_by_those_of_its_components_that_have_a_model_of_their_own_value() {
    let (rig, sample) = with_diodes();
    let (symbol, name) = (ProjectPart::Symbol { symbol: sample.symbol("D").id }, LibraryRef::own("D"));
    let add = || rig.session.add_to_library(Actor::User, symbol, true).unwrap();
    let nothing = AddedParts { names: vec![name.clone()], ..AddedParts::default() };

    set_value(&rig, &sample, "D3", "SS34");
    assert_eq!(add(), AddedParts { simulation_model: Some("BAT54".into()), ..nothing.clone() }, "D1 and D2 agree");
    for reference in ["D1", "D2"] {
        set_value(&rig, &sample, reference, "SS34");
    }
    assert_eq!(add(), AddedParts { model_of_old_value: true, ..nothing });
    assert_eq!(rig.library.simulation(&name).unwrap().model, None);
}

#[test]
fn t_session_48_a_part_of_the_library_that_is_placed_with_another_value_is_marked_from_the_start() {
    let (rig, sample) = with_diodes();
    let name = LibraryRef::own("BAT54");
    rig.session.add_to_library(Actor::User, component(&sample, "D1"), false).unwrap();
    for (value, expected) in [(None, None), (Some("bat54"), None), (Some("SS34"), Some("BAT54"))] {
        assert_eq!(place_as(&rig.session, sample.circuit.id, &name, value).left_out, []);
        let project = &rig.session.snapshot().project;
        let placed = project.circuits[0].components.last().unwrap();
        assert_eq!(placed.simulation_model(), Some(sample.simulation_models[0].id), "{value:?}");
        assert_eq!((&*placed.value, placed.value_of_model()), (value.unwrap_or("BAT54"), expected));
    }
}
