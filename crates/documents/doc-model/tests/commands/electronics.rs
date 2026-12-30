use std::sync::Arc;

use allsmith_doc_model::{
    Command, DocError, ExportItem, PartId, Project, apply,
    files::{from_files, to_files},
};
use allsmith_electronics_model::{
    testing::{Sample, simulating::models_from_values},
    *,
};

use crate::common::electronic_project;

fn project_with(sample: &Sample) -> Project {
    let mut project = Project::new("Lamp");
    project.symbols = sample.symbols.clone();
    project.footprints = sample.footprints.clone();
    project
}

#[test]
fn t_seam_29_a_circuit_is_added_edited_written_and_read() {
    let sample = Sample::new();
    let circuit = sample.circuit.id;
    let add = |reference: &str| CircuitEdit::AddComponent { component: sample.component("R", reference) };
    let project = project_with(&sample);
    let project = apply(&project, &Command::AddCircuit { circuit: Arc::new(sample.circuit.clone()) }).unwrap();
    let project = apply(&project, &Command::EditCircuit { circuit, edits: vec![add(""), add("R7")] }).unwrap();
    assert_eq!(from_files(&to_files(&project)).unwrap(), project);

    let before = project.clone();
    let refused = Command::EditCircuit { circuit, edits: vec![add(""), add("r7")] };
    assert_eq!(apply(&project, &refused), Err(DocError::ReferenceTaken { reference: "r7".into() }));
    assert_eq!(project, before);
    assert!(Arc::ptr_eq(&project.circuits[0], &before.circuits[0]));
}

#[test]
fn a_board_belongs_to_a_circuit_of_the_project_that_has_no_other() {
    let sample = Sample::new().with("R", &["R1"]);
    let mut project = project_with(&sample);
    let add = |board: Board| Command::AddBoard { board: Arc::new(board) };
    assert!(matches!(apply(&project, &add(sample.board())), Err(DocError::NotFound { what: "circuit", .. })));

    project.circuits.push(Arc::new(sample.circuit.clone()));
    let with_board = apply(&project, &add(sample.board())).unwrap();
    let second = apply(&with_board, &add(sample.board())).unwrap_err();
    assert!(matches!(second, DocError::InvalidArgs { field, .. } if field == "board.circuit"));
    let alone = Board::new(BoardId::new(), "Alone", None);
    assert_eq!(apply(&with_board, &add(alone)).unwrap().boards.len(), 2);

    let mut stranger = sample.board();
    Arc::make_mut(&mut stranger.placements[0]).component = ComponentId::new();
    assert!(matches!(apply(&project, &add(stranger)), Err(DocError::NotFound { what: "component", .. })));
}

#[test]
fn a_footprint_can_be_corrected_while_components_have_it() {
    let project = electronic_project();
    let known = Arc::clone(&project.footprints[0]);
    let set = |footprint: FootprintId, height: i64| {
        let edits = vec![FootprintEdit::SetHeight { height: Some(Length::from_um(height)) }];
        apply(&project, &Command::EditFootprint { footprint, edits })
    };
    let higher = Footprint { height: Some(Length::from_um(4_200)), ..Footprint::clone(&known) };
    let after = set(known.id, 4_200).unwrap();
    assert_eq!((&*after.footprints[0], after.footprints.len()), (&higher, project.footprints.len()));
    assert_eq!((&after.circuits, &after.boards), (&project.circuits, &project.boards));
    assert_eq!(from_files(&to_files(&after)).unwrap(), after);

    let unknown = set(FootprintId::new(), 4_200);
    assert!(matches!(unknown, Err(DocError::NotFound { what: "footprint", .. })));
    let below = set(known.id, -1).unwrap_err();
    assert!(matches!(&below, DocError::InvalidArgs { field, .. } if field == "height"), "{below}");
}

#[test]
fn t_elec_10_what_components_say_about_a_pin_follows_its_new_number() {
    let project = electronic_project();
    let component = project.circuits[0].components.iter().find(|component| component.pins.contains_key("1")).unwrap();
    let (symbol, usage) = (component.symbol, component.pins["1"].clone());
    let known = project.symbols.iter().find(|known| known.id == symbol).unwrap();
    let pin = known.pins().find(|pin| pin.number == "1").unwrap();
    let row = PinRow { number: "A1".into(), ..PinRow::from(pin) };
    let edits = vec![SymbolEdit::SetPin { number: "1".into(), pin: row }];
    let after = apply(&project, &Command::EditSymbol { symbol, edits }).unwrap();

    let pins = &after.circuits[0].component(component.id).unwrap().pins;
    assert_eq!((pins.get("A1"), pins.get("1"), pins.len()), (Some(&usage), None, component.pins.len()));
    let others = |project: &Project| {
        let circuit = &project.circuits[0];
        circuit.components.iter().filter(|component| component.symbol != symbol).cloned().collect::<Vec<_>>()
    };
    assert_eq!(others(&after), others(&project));
    assert_eq!(from_files(&to_files(&after)).unwrap(), after);

    let unknown = apply(&project, &Command::EditSymbol { symbol: SymbolId::new(), edits: Vec::new() });
    assert!(matches!(unknown, Err(DocError::NotFound { what: "symbol", .. })));
}

#[test]
fn a_circuit_is_deleted_together_with_its_board() {
    let project = electronic_project();
    let circuit = project.circuits[0].id;
    let deleted = apply(&project, &Command::DeleteCircuit { circuit }).unwrap();
    assert!(deleted.circuits.is_empty() && deleted.boards.is_empty());
    assert_eq!(deleted.symbols, project.symbols);
    let board = project.boards[0].id;
    let without_board = apply(&project, &Command::DeleteBoard { board }).unwrap();
    assert_eq!((without_board.circuits.len(), without_board.boards.len()), (1, 0));
}

#[test]
fn t_elec_05_a_deleted_component_leaves_the_board_and_its_tracks_stay() {
    let project = electronic_project();
    let (circuit, board) = (&project.circuits[0], &project.boards[0]);
    let gone = circuit.by_reference("R1").unwrap().id;
    assert!(board.placement(gone).is_some() && !circuit.components[0].pins.is_empty());
    let (wires, labels, supplies, texts) = Default::default();
    let edits = vec![CircuitEdit::Delete { components: vec![gone], wires, labels, supplies, texts }];
    let deleted = apply(&project, &Command::EditCircuit { circuit: circuit.id, edits }).unwrap();
    let (circuit_after, board_after) = (&deleted.circuits[0], &deleted.boards[0]);
    assert!(circuit_after.component(gone).is_none() && board_after.placement(gone).is_none());
    assert_eq!(circuit_after.pages, circuit.pages, "drawn wires stay");
    assert_eq!(board_after.placements.len(), board.placements.len() - 1);
    assert_eq!((&board_after.tracks, &board_after.vias), (&board.tracks, &board.vias));
}

#[test]
fn names_are_trimmed_and_never_empty() {
    let project = electronic_project();
    let (circuit, board) = (project.circuits[0].id, project.boards[0].id);
    let renamed = apply(&project, &Command::RenameCircuit { circuit, name: " Power ".into() }).unwrap();
    let renamed = apply(&renamed, &Command::RenameBoard { board, name: "Power board ".into() }).unwrap();
    assert_eq!((renamed.circuits[0].name.as_str(), renamed.boards[0].name.as_str()), ("Power", "Power board"));
    assert!(apply(&project, &Command::RenameBoard { board, name: "  ".into() }).is_err());
}

#[test]
fn t_doc_28_boards_are_left_out_of_an_export_of_several_and_put_back() {
    let (second, lid) = (BoardId::new(), PartId::new());
    let added = [
        Command::AddBoard { board: Arc::new(Board::new(second, "Second", None)) },
        Command::AddPart { id: lid, name: "Lid".into() },
    ];
    let before = added.iter().fold(electronic_project(), |project, command| apply(&project, command).unwrap());
    let first = before.boards[0].id;
    let choose = |project: &Project, items: &[ExportItem], chosen| {
        apply(project, &Command::ChooseForExport { items: items.to_vec(), chosen })
    };
    let is_said = |project: &Project, board: BoardId| {
        to_files(project)[&format!("boards/{board}.json")].contains("left_out_of_export")
    };
    assert!([first, second].iter().all(|board| !is_said(&before, *board)), "files from before B87 stay as they are");

    let both_kinds = [ExportItem::Board(first), ExportItem::Part(lid)];
    let left_out = choose(&before, &both_kinds, false).unwrap();
    assert_eq!([first, second].map(|board| is_said(&left_out, board)), [true, false]);
    let is_left_out = |project: &Project| {
        (project.board(first).unwrap().left_out_of_export, project.part(lid).unwrap().left_out_of_export)
    };
    assert_eq!((is_left_out(&before), is_left_out(&left_out)), ((false, false), (true, true)));
    assert!(Arc::ptr_eq(&left_out.boards[1], &before.boards[1]), "nobody works out the other board again");
    assert_eq!(from_files(&to_files(&left_out)).unwrap(), left_out);
    assert_eq!(choose(&left_out, &both_kinds, true).unwrap(), before, "nothing else has changed");

    let nobody = ExportItem::Board(BoardId::new());
    let refused = choose(&before, &[ExportItem::Board(first), nobody], false);
    assert!(matches!(refused, Err(DocError::NotFound { what: "board", .. })), "{refused:?}");
}

#[test]
fn t_elec_08_a_symbol_or_footprint_in_use_names_its_users() {
    let project = electronic_project();
    let symbol = |name: &str| project.symbols.iter().find(|symbol| symbol.name == name).unwrap().id;
    let by = |command: Command| match apply(&project, &command) {
        Err(DocError::InUse { by, .. }) => by,
        other => panic!("{other:?}"),
    };
    assert_eq!(by(Command::DeleteSymbol { symbol: symbol("R") }), ["R1", "r_2"]);
    assert_eq!(by(Command::DeleteSymbol { symbol: symbol("GND") }), ["GND"]);
    assert_eq!(by(Command::DeleteFootprint { footprint: project.footprints[0].id }), ["R1", "U1"]);
    let freed = apply(&project, &Command::DeleteSymbol { symbol: symbol("C") }).unwrap();
    assert_eq!(freed.symbols.len(), project.symbols.len() - 1);
}

#[test]
fn t_elec_24_a_simulation_model_in_use_names_its_users() {
    let project = electronic_project();
    let (circuit, component) = (project.circuits[0].id, &project.circuits[0].components[0]);
    let used = component.simulation_model().unwrap();
    let delete = |project: &Project, simulation_model: SimulationModelId| {
        apply(project, &Command::DeleteSimulationModel { simulation_model })
    };
    let expected = DocError::InUse { what: "simulation model", by: vec!["R1".into()] };
    assert_eq!(delete(&project, used), Err(expected));
    let free = vec![CircuitEdit::SetSimulation { components: vec![component.id], simulation: None }];
    let freed = apply(&project, &Command::EditCircuit { circuit, edits: free }).unwrap();
    let deleted = delete(&freed, used).unwrap();
    assert_eq!(deleted.simulation_models.len(), project.simulation_models.len() - 1);
    assert_eq!(delete(&deleted, used), Err(DocError::NotFound { what: "simulation model", id: used.to_string() }));
}

#[test]
fn a_simulation_model_is_added_and_renamed_like_other_documents() {
    let project = Project::new("Lamp");
    let model = Arc::new(models_from_values().remove(0));
    let add = Command::AddSimulationModel { simulation_model: model.clone() };
    let added = apply(&project, &add).unwrap();
    assert_eq!(added.simulation_models, std::slice::from_ref(&model));
    assert!(matches!(apply(&added, &add), Err(DocError::InvalidArgs { field, .. }) if field == "simulation_model.id"));
    let rename = |name: &str| Command::RenameSimulationModel { simulation_model: model.id, name: name.into() };
    assert_eq!(apply(&added, &rename(" 1N4148 ")).unwrap().simulation_models[0].name, "1N4148");
    assert!(apply(&added, &rename(" ")).is_err() && apply(&project, &rename("1N4148")).is_err());

    let mut wrong = SimulationModel::clone(&model);
    let Behavior::DataSheet(DataSheet::Diode { forward_current, .. }) = &mut wrong.behavior else {
        panic!("{wrong:?}")
    };
    *forward_current = Quantity::try_from(0.0).unwrap();
    let refused = apply(&project, &Command::AddSimulationModel { simulation_model: wrong.into() }).unwrap_err();
    let DocError::InvalidArgs { field, .. } = &refused else { panic!("{refused}") };
    assert_eq!(field, "simulation_model.behavior.forward_current");
}

#[test]
fn a_circuit_from_outside_is_checked_as_a_whole() {
    let sample = Sample::new().with("R", &["R1"]);
    let project = project_with(&sample);
    let mut circuit = sample.circuit.clone();
    circuit.components.push(Arc::new(sample.component("R", "r1")));
    let add = |circuit: Circuit| apply(&project, &Command::AddCircuit { circuit: Arc::new(circuit) });
    assert_eq!(add(circuit), Err(DocError::ReferenceTaken { reference: "r1".into() }));

    let mut circuit = sample.circuit.clone();
    Arc::make_mut(&mut circuit.components[0]).symbol = SymbolId::new();
    assert!(matches!(add(circuit), Err(DocError::NotFound { what: "symbol", .. })));
    let mut circuit = sample.circuit.clone();
    circuit.pages.clear();
    assert!(add(circuit).is_err());
}
