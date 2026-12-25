//! Circuits with parts of the library that ships.

use std::{path::Path, sync::Arc};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{Circuit, CircuitId, LibraryRef, Page, PageId};
use allsmith_part_library::{KicadShapes, PartLibrary, Places};
use allsmith_session::{
    Actor, ChangeRequest, CircuitStep, DraftRequest, HostMode, NewComponent, PinName, Session, SessionDeps,
    testing::{FakeKernel, MemoryRepository},
};

#[test]
fn t_seam_31_library_parts_are_copied_placed_and_connected_in_one_change() {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.deps/library/kicad.parts");
    assert!(shipped.is_file(), "run scripts/fetch-libraries.ps1 first");
    let library = Arc::new(PartLibrary::new(Places { shipped, own: None, shapes: KicadShapes::installed() }));
    let deps =
        SessionDeps { kernel: Arc::new(FakeKernel::new()), repository: Arc::new(MemoryRepository::new()), library };
    let session = Session::open(deps, HostMode::App).unwrap();
    let (id, page) = (CircuitId::new(), Page::new(PageId::new(), "Page 1"));
    let (pages, components, accepted) = (vec![Arc::new(page)], Vec::new(), Vec::new());
    let circuit = Circuit { id, name: "Divider".into(), pages, components, accepted };
    let commands = vec![Command::AddCircuit { circuit: Arc::new(circuit) }];
    session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();

    let resistor = || NewComponent {
        symbol: LibraryRef::new("Device", "R"),
        reference: None,
        value: Some("10k".into()),
        footprint: Some(LibraryRef::new("Resistor_SMD", "R_0603_1608Metric")),
        unit: 1,
        page: None,
        at: None,
        turn: Default::default(),
        mirrored: false,
    };
    let pins = ["R1.2", "R2.1"].map(|pin| PinName(pin.into())).into();
    let steps = vec![
        CircuitStep::AddComponents { components: vec![resistor(), resistor()] },
        CircuitStep::Connect { net: "MID".into(), pins },
    ];
    let before = session.snapshot();
    let request = DraftRequest { actor: Actor::User, base_revision: None, circuit: id, steps, label: None };
    let outcome = session.draft(request).unwrap();
    assert_eq!(outcome.revision, before.revision + 1);

    let project = session.snapshot().project.clone();
    assert_eq!((project.symbols.len(), project.footprints.len()), (1, 1), "one copy of each");
    let state = session.view().circuit(id).unwrap();
    let components = &state.circuit.components;
    assert_eq!(components.iter().map(|component| component.reference.as_str()).collect::<Vec<_>>(), ["R1", "R2"]);
    assert!(components.iter().all(|component| component.units.len() == 1 && component.footprint.is_some()));
    assert_ne!(components[0].units[0].at, components[1].units[0].at);
    assert_eq!(state.netlist.net(&"MID".into()).unwrap().pins.len(), 2);

    session.undo(Actor::User, None).unwrap();
    assert_eq!(session.snapshot().project, before.project);
}
