//! Single symbols and footprints from files of KiCad.

use std::{path::Path, sync::Arc};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{Circuit, CircuitId, LibraryRef, Page, PageId};
use allsmith_part_library::{PartKind, PartSource, Query};
use allsmith_session::{Actor, CircuitStep, DraftRequest, ErrorCode, ImportedParts, SessionError, is_part_file};
use serde_json::json;

use crate::common::{Rig, code};

const FOOTPRINT: &str = r#"(footprint "Clip" (version 20260206) (layer "F.Cu")
(pad "1" smd rect (at 0 -1) (size 1 0.5) (layers "F.Cu" "F.Mask"))
(pad "2" smd rect (at 0 1) (size 1 0.5) (layers "F.Cu" "F.Mask"))
(something_new 1))"#;

/// A symbol with one pin for each name.
fn library(names: &[&str]) -> String {
    let symbol = |name: &&str| {
        format!(
            r#"(symbol "{name}" (property "Reference" "X") (property "Value" "{name}") (symbol "{name}_1_1"
            (pin passive line (at 0 0 0) (length 2.54) (name "A") (number "1"))))"#
        )
    };
    format!("(kicad_symbol_lib (version 20251024) {})", names.iter().map(symbol).collect::<String>())
}

fn import(rig: &Rig, path: &str) -> Result<ImportedParts, SessionError> {
    rig.session.import_parts(Actor::User, None, Path::new(path))
}

fn own(name: &str) -> LibraryRef {
    LibraryRef::own(name)
}

#[test]
fn t_lib_08_symbols_of_one_file_arrive_in_one_undo_step() {
    let rig = Rig::app();
    rig.repository.add_external("parts/clips.kicad_sym", library(&["Clip", "Clamp"]));
    let before = rig.session.snapshot();
    let imported = import(&rig, "parts/clips.kicad_sym").unwrap();
    assert_eq!((&imported.symbols[..], imported.footprints.len()), (&[own("Clip"), own("Clamp")][..], 0));
    let after = rig.session.snapshot();
    assert_eq!((after.revision, after.project.symbols.len()), (before.revision + 1, 2));
    assert_eq!(after.undo.as_ref().unwrap().label, "Import symbols");
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(rig.session.snapshot().project, before.project);
}

#[test]
fn t_lib_08_an_imported_part_is_used_like_one_of_the_library() {
    let rig = Rig::app();
    rig.repository.add_external("Clip.KICAD_MOD", FOOTPRINT);
    rig.repository.add_external("clip.kicad_sym", library(&["Clip"]));
    let imported = import(&rig, "Clip.KICAD_MOD").unwrap();
    assert_eq!(imported.footprints, [own("Clip")]);
    let left_out: Vec<_> = imported.left_out.iter().map(|entry| (entry.what.as_str(), entry.line)).collect();
    assert_eq!(left_out, [("unknown contents `something_new`", 4)]);
    import(&rig, "clip.kicad_sym").unwrap();

    let parts = rig.session.view().electronic_parts();
    let search = |kind| parts.search(&Query { kind, text: "own clip".into(), page: 0 }).unwrap();
    for (kind, pins) in [(PartKind::Symbol, 1), (PartKind::Footprint, 2)] {
        let page = search(kind);
        assert_eq!((page.total, &page.entries[0].name, page.entries[0].pins), (1, &own("Clip"), pins));
    }

    let (circuit, page) = (CircuitId::new(), Page::new(PageId::new(), "Page 1"));
    let (pages, components, accepted) = (vec![Arc::new(page)], Vec::new(), Vec::new());
    let new = Circuit { id: circuit, name: "Main".into(), pages, components, accepted };
    rig.user(vec![Command::AddCircuit { circuit: Arc::new(new) }]).unwrap();
    let components = json!([{ "symbol": "Own:Clip", "footprint": "Own:Clip" }]);
    let step = json!({ "type": "add_components", "components": components });
    let steps: Vec<CircuitStep> = vec![serde_json::from_value(step).unwrap()];
    let request = DraftRequest { actor: Actor::User, base_revision: None, circuit, steps, label: None };
    rig.session.draft(request).unwrap();
    let project = rig.session.snapshot().project.clone();
    assert_eq!((project.symbols.len(), project.footprints.len()), (1, 1), "nothing is copied a second time");
    let component = &project.circuits[0].components[0];
    assert_eq!(component.footprint, Some(project.footprints[0].id));
}

#[test]
fn t_lib_08_what_cannot_be_taken_over_changes_nothing() {
    let rig = Rig::app();
    let many: Vec<String> = (0..101).map(|number| format!("S{number}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let files = [
        ("empty.kicad_sym", library(&[]), ErrorCode::NotFound),
        ("many.kicad_sym", library(&many), ErrorCode::LimitReached),
        ("broken.kicad_mod", "(footprint".to_owned(), ErrorCode::KicadUnreadable),
        ("old.kicad_mod", FOOTPRINT.replace("20260206", "20221018"), ErrorCode::KicadVersion),
        ("blinker.kicad_pro", "{}".to_owned(), ErrorCode::InvalidArgs),
    ];
    let before = rig.session.snapshot();
    for (file, text, expected) in files {
        rig.repository.add_external(file, text);
        assert_eq!(code(import(&rig, file)), expected, "{file}");
    }
    assert_eq!(rig.session.snapshot().revision, before.revision);

    rig.repository.add_external("clip.kicad_sym", library(&["Clip"]));
    import(&rig, "clip.kicad_sym").unwrap();
    let twice = import(&rig, "clip.kicad_sym").unwrap_err();
    assert!(twice.code == ErrorCode::InvalidArgs && twice.message.contains("Own:Clip"), "{twice}");
    assert_eq!(rig.session.snapshot().project.symbols.len(), 1);
}

#[test]
fn files_with_parts_are_told_from_projects() {
    for (path, expected) in [("a.kicad_sym", true), ("b/A.KICAD_MOD", true), ("a.kicad_pcb", false), ("a", false)] {
        assert_eq!(is_part_file(Path::new(path)), expected, "{path}");
    }
}
