//! Parts on their way from a project into the user's own library.

use std::{path::Path, sync::Arc};

use allsmith_electronics_model::{LibraryRef, Symbol};
use allsmith_part_library::{PartKind, PartSource, Query, testing::MemoryLibrary};
use allsmith_session::{
    Actor, ErrorCode, HostMode, ProjectPart, Session, SessionDeps,
    testing::{FakeKernel, MemoryRepository},
};

use crate::common::{Rig, code};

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

fn other_project(library: Arc<MemoryLibrary>) -> Session {
    let (kernel, repository) = (Arc::new(FakeKernel::new()), Arc::new(MemoryRepository::new()));
    Session::open(SessionDeps { kernel, repository, library }, HostMode::App).unwrap()
}

#[test]
fn t_lib_03_another_project_finds_a_part_that_was_added() {
    let (rig, clip) = with_clip();
    let other = other_project(rig.library.clone());
    let name = LibraryRef::own("Clip");
    assert!(other.view().electronic_parts().symbol(&name).is_err());

    let before = rig.session.snapshot();
    let added = rig.session.add_to_library(Actor::User, clip, false).unwrap();
    assert_eq!(added, [name.clone(), name.clone()], "the symbol and the footprint that it proposes");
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
    assert_eq!(rig.session.add_to_library(Actor::Agent, clip, false).unwrap(), [name.clone(), name.clone()]);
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
