//! Notes, surface marks, part numbers and the parts list of a drawing.

use std::collections::BTreeMap;

use allsmith_doc_model::{
    Command, DimensionTarget, DocError, DrawingView, InstanceId, ModelRef, Note, NoteId, NoteKind, Point2, Project,
    Removal, ViewDirection, ViewId, ViewKind, ViewSide, apply,
    files::{from_files, to_files},
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::*;

fn front() -> ViewId {
    ViewId(Uuid::from_u128(0x3101))
}

fn text(text: &str) -> NoteKind {
    NoteKind::Text { text: text.to_owned() }
}

fn note(kind: NoteKind) -> Note {
    Note { id: NoteId::new(), view: None, on: None, at: [60.0, 40.0], kind }
}

fn at_edge(kind: NoteKind) -> Note {
    let on = Some(DimensionTarget { instance: None, shape: edge(EXTRUDE) });
    Note { view: Some(front()), on, at: [-30.0, 25.0], ..note(kind) }
}

fn add(note: Note) -> Result<Project, DocError> {
    apply(&full_project(), &Command::AddNote { drawing: DRAWING, note })
}

fn the_drawing(project: &Project) -> Value {
    serde_json::from_str(&to_files(project)[&format!("drawings/{DRAWING}.json")]).unwrap()
}

fn field_of(refused: DocError) -> String {
    match refused {
        DocError::InvalidArgs { field, .. } => field,
        other => panic!("{other:?}"),
    }
}

/// `full_project` with a view of its assembly, which comes first in what is returned.
fn with_assembly_view() -> (DrawingView, Project) {
    let project = full_project();
    let model = ModelRef::Assembly(project.assemblies[0].id);
    let kind = ViewKind::Base { model, direction: ViewDirection::Front, exploded: 0.0 };
    let view = DrawingView::new(kind, [200.0, 150.0]);
    let project = apply(&project, &Command::AddView { drawing: DRAWING, view: view.clone() }).unwrap();
    (view, project)
}

#[test]
fn t_doc_54_notes_and_marks_are_kept_edited_and_deleted() {
    let longest = format!("{}{}", "ä".repeat(491), "\n".repeat(9));
    let target = |shape: Value| json!({ "instance": null, "shape": shape });
    let edge_of_note = target(serde_json::to_value(edge(EXTRUDE)).unwrap());
    for (note, written) in [
        (
            note(text("Deburr all edges")),
            json!({ "at": [60.0, 40.0], "kind": { "type": "text", "text": "Deburr all edges" } }),
        ),
        (note(text(&longest)), json!({ "at": [60.0, 40.0], "kind": { "type": "text", "text": longest } })),
        (
            at_edge(text("Glue here")),
            json!({ "view": front(), "on": edge_of_note, "at": [-30.0, 25.0], "kind": { "type": "text", "text": "Glue here" } }),
        ),
        (
            at_edge(NoteKind::Surface { removal: Removal::Required, ra: 3.2 }),
            json!({
                "view": front(), "on": edge_of_note, "at": [-30.0, 25.0],
                "kind": { "type": "surface", "removal": "required", "ra": 3.2 }
            }),
        ),
        (
            note(NoteKind::Surface { removal: Removal::NotAllowed, ra: 0.001 }),
            json!({ "at": [60.0, 40.0], "kind": { "type": "surface", "removal": "not_allowed", "ra": 0.001 } }),
        ),
    ] {
        let id = note.id;
        let added = add(note.clone()).unwrap();
        let mut stored = the_drawing(&added)["notes"][0].clone();
        assert_eq!(stored.as_object_mut().unwrap().remove("id"), Some(json!(id)));
        assert_eq!(stored, written);
        assert_eq!(from_files(&to_files(&added)).unwrap(), added);

        let moved = Note { at: [1.0, 2.0], ..note };
        let edited = apply(&added, &Command::EditNote { drawing: DRAWING, note: moved.clone() }).unwrap();
        assert_eq!(edited.drawings[0].notes, [moved]);
        let deleted = apply(&edited, &Command::DeleteNote { drawing: DRAWING, note: id }).unwrap();
        assert_eq!(deleted, full_project(), "nothing is left of it, also not in the file");
        assert_eq!(the_drawing(&deleted).get("notes"), None);
    }
    let said_nothing: NoteKind = serde_json::from_value(json!({ "type": "surface", "ra": 1.6 })).unwrap();
    assert_eq!(said_nothing, NoteKind::Surface { removal: Removal::Either, ra: 1.6 });
}

#[test]
fn t_doc_54_notes_that_make_no_sense_are_refused_with_the_field() {
    let surface = |ra| NoteKind::Surface { removal: Removal::Either, ra };
    let gone = ViewId(Uuid::from_u128(0x3199));
    let instance = Some(InstanceId(Uuid::from_u128(0x2102)));
    let elsewhere = Some(DimensionTarget { instance, shape: edge(EXTRUDE) });
    for (note, field) in [
        (note(text("")), "kind.text"),
        (note(text(" \n ")), "kind.text"),
        (note(text(&"x".repeat(501))), "kind.text"),
        (note(text(&"line\n".repeat(11))), "kind.text"),
        (note(surface(0.0)), "kind.ra"),
        (note(surface(0.0009)), "kind.ra"),
        (note(surface(-3.2)), "kind.ra"),
        (note(surface(f64::NAN)), "kind.ra"),
        (note(surface(1000.1)), "kind.ra"),
        (Note { at: [f64::INFINITY, 0.0], ..note(surface(3.2)) }, "at"),
        (Note { view: None, ..at_edge(text("no view")) }, "view"),
        (Note { on: elsewhere, ..at_edge(text("not in this view")) }, "on.instance"),
    ] {
        assert_eq!(field_of(add(note.clone()).unwrap_err()), format!("note.{field}"), "{note:?}");
    }
    let nowhere = Note { view: Some(gone), ..note(text("on a view that is not there")) };
    assert!(matches!(add(nowhere), Err(DocError::NotFound { what: "view", .. })));
    let unknown = note(text("never added"));
    for command in [
        Command::EditNote { drawing: DRAWING, note: unknown.clone() },
        Command::DeleteNote { drawing: DRAWING, note: unknown.id },
    ] {
        let refused = apply(&full_project(), &command).unwrap_err();
        assert!(matches!(refused, DocError::NotFound { what: "note", .. }), "{command:?}: {refused:?}");
    }
}

#[test]
fn t_doc_54_no_two_notes_have_the_same_id() {
    let once = note(text("once"));
    let project = add(once.clone()).unwrap();
    let twice = apply(&project, &Command::AddNote { drawing: DRAWING, note: once });
    assert_eq!(field_of(twice.unwrap_err()), "note.id");

    let file = format!("drawings/{DRAWING}.json");
    let mut drawing = the_drawing(&project);
    let stored = drawing["notes"][0].clone();
    drawing["notes"].as_array_mut().unwrap().push(stored);
    let mut files = to_files(&project);
    files.insert(file.clone(), drawing.to_string());
    let damaged = from_files(&files).unwrap_err();
    assert!(matches!(&damaged, DocError::CorruptFile { file: named, .. } if *named == file), "{damaged:?}");
}

#[test]
fn t_doc_54_a_note_goes_with_its_view_and_outlives_its_edge() {
    let stays = note(text("on the sheet"));
    let goes = at_edge(text("at the edge"));
    let both = apply(&add(goes.clone()).unwrap(), &Command::AddNote { drawing: DRAWING, note: stays.clone() }).unwrap();
    let without_view = apply(&both, &Command::DeleteView { drawing: DRAWING, view: front() }).unwrap();
    assert_eq!(without_view.drawings[0].notes, [stays]);

    let without_edge = apply(&both, &Command::DeleteFeature { part: PART, feature: feature_id(EXTRUDE) }).unwrap();
    assert_eq!(without_edge.drawings[0].notes, both.drawings[0].notes);
    let moved = Note { at: [0.0, 5.0], ..goes.clone() };
    apply(&without_edge, &Command::EditNote { drawing: DRAWING, note: moved }).unwrap();
    let again = Note { id: NoteId::new(), ..goes };
    let refused = apply(&without_edge, &Command::AddNote { drawing: DRAWING, note: again }).unwrap_err();
    assert!(matches!(refused, DocError::NotFound { what: "feature", .. }), "{refused:?}");
}

#[test]
fn t_doc_54_part_numbers_belong_to_views_of_an_assembly() {
    let (view, project) = with_assembly_view();
    let edit = |project: &Project, view: DrawingView| apply(project, &Command::EditView { drawing: DRAWING, view });
    let numbered = |view: &DrawingView, places: &[(InstanceId, Point2)]| {
        let part_numbers = Some(places.iter().copied().collect::<BTreeMap<_, _>>());
        DrawingView { part_numbers, ..view.clone() }
    };
    let bolt = project.assemblies[0].instances[0].id;
    let gone = InstanceId(Uuid::from_u128(0x2199));
    for (places, written) in
        [(vec![], json!({})), (vec![(bolt, [80.0, 12.5])], json!({ bolt.to_string(): [80.0, 12.5] }))]
    {
        let edited = edit(&project, numbered(&view, &places)).unwrap();
        let drawing = the_drawing(&edited);
        let stored = drawing["views"].as_array().unwrap().iter().find(|stored| stored["id"] == json!(view.id)).unwrap();
        assert_eq!(stored["part_numbers"], written);
        assert_eq!(from_files(&to_files(&edited)).unwrap(), edited);
        let off = edit(&edited, view.clone()).unwrap();
        assert_eq!(off, project, "nothing is left of them, also not in the file");
    }

    let side = ViewKind::Projected { parent: view.id, side: ViewSide::Right };
    let side = numbered(&DrawingView::new(side, [320.0, 150.0]), &[]);
    apply(&project, &Command::AddView { drawing: DRAWING, view: side }).unwrap();

    let refused = |view: DrawingView| edit(&project, view).unwrap_err();
    let of_a_part = full_project().drawings[0].views[0].clone();
    assert_eq!(field_of(refused(numbered(&of_a_part, &[]))), "view.part_numbers");
    assert_eq!(field_of(refused(numbered(&view, &[(bolt, [f64::NAN, 0.0])]))), format!("view.part_numbers.{bolt}"));
    assert!(matches!(refused(numbered(&view, &[(gone, [0.0, 0.0])])), DocError::NotFound { what: "instance", .. }));

    let turned_to_the_part = DrawingView { kind: of_a_part.kind, ..numbered(&view, &[]) };
    let with_numbers = edit(&project, numbered(&view, &[])).unwrap();
    let refused = edit(&with_numbers, turned_to_the_part).unwrap_err();
    assert_eq!(field_of(refused), "view.part_numbers");
}

/// Otherwise a view could not even be renamed any more after an instance is gone whose number somebody had dragged.
#[test]
fn t_doc_54_a_view_can_be_edited_after_a_numbered_instance_is_gone() {
    let (view, project) = with_assembly_view();
    let assembly = project.assemblies[0].id;
    let bolt = project.assemblies[0].instances[0].id;
    let numbered = DrawingView { part_numbers: Some(BTreeMap::from([(bolt, [80.0, 10.0])])), ..view };
    let edit = |view: DrawingView| Command::EditView { drawing: DRAWING, view };
    let project = apply(&project, &edit(numbered.clone())).unwrap();
    let project = apply(&project, &Command::DeleteInstance { assembly, instance: bolt }).unwrap();
    let renamed = DrawingView { name: "Numbers".to_owned(), ..numbered };
    let project = apply(&project, &edit(renamed.clone())).unwrap();
    assert_eq!(project.drawings[0].views.last(), Some(&renamed));
}

#[test]
fn t_doc_54_the_parts_list_is_switched_on_and_off() {
    let show = |project: &Project, shown| apply(project, &Command::SetPartsList { drawing: DRAWING, shown });
    let shown = show(&full_project(), true).unwrap();
    assert_eq!(the_drawing(&shown)["parts_list"], json!(true));
    assert_eq!(from_files(&to_files(&shown)).unwrap(), shown);
    let hidden = show(&shown, false).unwrap();
    assert_eq!(hidden, full_project(), "nothing is left of it, also not in the file");
}
