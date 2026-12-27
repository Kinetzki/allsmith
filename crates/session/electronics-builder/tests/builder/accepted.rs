//! A problem that the user accepted counts again as soon as it is another one (A132).

use std::sync::Arc;

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{ElectronicsState, SolveSketch, accepted_in_circuit, accepted_on_board, update};
use allsmith_electronics_model::{
    CircuitEdit, ComponentSimulation, CopperLayer, Details, Point, Track,
    apply::edited_circuit,
    matching_pins,
    testing::{
        Sample,
        simulating::{diode, model_from_file},
        track,
    },
};
use allsmith_electronics_state::{BoardRule, BoardState, CircuitRule, CircuitState};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

const NOTE: &str = "The connector needs it";

fn project(sample: &Sample) -> Project {
    let mut project = Project::new("Test");
    project.circuits.push(Arc::new(sample.circuit.clone()));
    project.symbols.clone_from(&sample.symbols);
    project.footprints.clone_from(&sample.footprints);
    project.simulation_models.clone_from(&sample.simulation_models);
    project
}

fn line(net: &str, y: i64) -> Vec<Arc<Track>> {
    track(net, CopperLayer::FRONT, &[Point::um(20_000, y), Point::um(30_000, y)])
}

#[test]
fn t_drc_06_an_accepted_violation_counts_again_when_an_item_of_it_changes() {
    let sample = Sample::new().with("R", &["R1"]).connect("A", &[("R1", "1")]).connect("B", &[("R1", "2")]);
    let mut project = project(&sample);
    let mut board = sample.board();
    // 0.1 mm of air between them.
    board.tracks = [line("A", 10_000), line("B", 10_300)].concat();
    project.boards.push(Arc::new(board));
    let note = |state: &BoardState| {
        let mut found = state.problems.iter().filter(|problem| problem.rule == BoardRule::Clearance);
        let note = found.next().expect("they are too close").note.clone();
        assert!(found.next().is_none());
        note
    };
    let settled = |state: &ElectronicsState| {
        let version = state.boards.values().next().unwrap();
        Arc::clone(version.settle(&|| true).unwrap())
    };

    let first = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let state = settled(&first);
    assert_eq!(note(&state), None);
    let problem = state.problems.iter().find(|problem| problem.rule == BoardRule::Clearance).unwrap();
    let accepted = accepted_on_board(&state, problem, NOTE.into());
    Arc::make_mut(&mut project.boards[0]).accepted.push(Arc::new(accepted));
    let accepted = update(&project, &first, NO_SKETCHES);
    assert_eq!(note(&settled(&accepted)).as_deref(), Some(NOTE));

    type Change = fn(&mut Vec<Arc<Track>>);
    let cases: [(&str, Change, Option<&str>); 4] = [
        ("another track", |tracks| tracks.extend(line("A", 25_000)), Some(NOTE)),
        ("one of them is gone and back", |tracks| tracks.reverse(), Some(NOTE)),
        ("one of them is 1 µm longer", |tracks| Arc::make_mut(&mut tracks[1]).to.x += 1_000, None),
        ("one of them belongs to another net", |tracks| Arc::make_mut(&mut tracks[0]).net = Some("C".into()), None),
    ];
    for (what, change, expected) in cases {
        let mut project = project.clone();
        change(&mut Arc::make_mut(&mut project.boards[0]).tracks);
        let after = update(&project, &accepted, NO_SKETCHES);
        let shown = after.boards.values().next().unwrap().state();
        assert_eq!(note(shown).as_deref(), expected, "{what}, before the check has run again");
        assert_eq!(note(&settled(&after)).as_deref(), expected, "{what}");
    }
}

#[test]
fn t_erc_06_an_accepted_problem_counts_again_when_a_pin_of_it_gets_another_net() {
    let sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "1")]);
    let state = |project: &Project| -> Arc<CircuitState> {
        let state = update(project, &ElectronicsState::default(), NO_SKETCHES);
        Arc::clone(&state.circuits[&project.circuits[0].id])
    };
    // What a single pin is connected to leads nowhere.
    let of_r1 = |state: &CircuitState| {
        let mut found = state.problems.iter().filter(|problem| problem.rule == CircuitRule::IsolatedPinLabel);
        let problem = found.next().expect("the name leads nowhere").clone();
        assert!(found.next().is_none());
        problem
    };
    let mut project = project(&sample);
    let shown = state(&project);
    let problem = of_r1(&shown);
    assert_eq!(problem.note, None);
    let accepted = accepted_in_circuit(&shown, &problem, NOTE.into());
    Arc::make_mut(&mut project.circuits[0]).accepted.push(Arc::new(accepted));
    assert_eq!(of_r1(&state(&project)).note.as_deref(), Some(NOTE));

    let changed = |change: &dyn Fn(Sample) -> Sample| {
        let changed = change(Sample { circuit: (*project.circuits[0]).clone(), ..sample.clone() });
        let mut project = project.clone();
        project.circuits[0] = Arc::new(changed.circuit);
        of_r1(&state(&project))
    };
    let elsewhere = changed(&|sample| sample.with("R", &["R3"]).connect("C", &[("R2", "1"), ("R3", "1")]));
    assert_eq!(elsewhere.note.as_deref(), Some(NOTE), "a change somewhere else");
    let another = changed(&|sample| sample.connect("B", &[("R1", "1")]));
    assert_eq!((&another.items, another.note), (&problem.items, None), "the same pin on another net");
}

#[test]
fn t_erc_07_an_accepted_warning_about_a_model_counts_again_when_the_value_changes_again() {
    let mut sample = Sample::new();
    sample.symbols.push(diode().into());
    sample.simulation_models.push(model_from_file("1N4148", &["A", "K"], &["*"]).into());
    let sample = sample.with("D", &["D1"]);
    let (id, model) = (sample.id_of("D1"), &sample.simulation_models[0]);
    let given = ComponentSimulation::given(model.id, matching_pins(model, sample.symbol("D")).unwrap());
    let edit = |project: &mut Project, edit: CircuitEdit| {
        let circuit = edited_circuit(&project.circuits[0], project.catalog(), &[edit]).unwrap();
        project.circuits[0] = Arc::new(circuit);
    };
    let set_value = |project: &mut Project, value: &str| {
        let details = Details { value: value.into(), ..project.circuits[0].component(id).unwrap().details() };
        edit(project, CircuitEdit::SetDetails { component: id, details });
    };
    let give_model = |project: &mut Project| {
        let simulation = Some(given.clone());
        edit(project, CircuitEdit::SetSimulation { components: vec![id], simulation });
    };
    let mut state = ElectronicsState::default();
    let mut warning = |project: &Project| {
        state = update(project, &state, NO_SKETCHES);
        let circuit = Arc::clone(&state.circuits[&project.circuits[0].id]);
        let found = circuit.problems.iter().find(|problem| problem.rule == CircuitRule::ModelOfOldValue).cloned();
        (circuit, found)
    };

    let mut project = project(&sample);
    set_value(&mut project, "1N4148");
    give_model(&mut project);
    assert_eq!(warning(&project).1, None);
    set_value(&mut project, "SS34");
    let (circuit, Some(problem)) = warning(&project) else { panic!("it is still the old part") };
    let accepted = accepted_in_circuit(&circuit, &problem, NOTE.into());
    Arc::make_mut(&mut project.circuits[0]).accepted.push(Arc::new(accepted));
    let mut note = |project: &Project| warning(project).1.expect("it is still the old part").note;
    assert_eq!(note(&project).as_deref(), Some(NOTE));
    set_value(&mut project, "BAT54");
    assert_eq!(note(&project), None, "nobody has accepted that for this part");
    set_value(&mut project, "SS34");
    assert_eq!(note(&project).as_deref(), Some(NOTE), "this was accepted");

    give_model(&mut project);
    assert_eq!(warning(&project).1, None, "nothing but the simulation is another one now");
}
