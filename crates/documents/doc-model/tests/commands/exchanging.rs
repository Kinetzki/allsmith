//! Another part in the place of one in an assembly.

use allsmith_doc_model::*;
use uuid::Uuid;

use crate::common::*;

const INSTANCE: InstanceId = InstanceId(Uuid::from_u128(0x2103));

fn exchange(instance: InstanceId, part: PartId) -> Command {
    Command::ExchangePart { assembly: ASSEMBLY, instance, part }
}

/// The full project with one more part.
fn with_another_part(name: &str) -> (Project, PartId) {
    let part = PartId::new();
    let project = apply(&full_project(), &Command::AddPart { id: part, name: name.into() }).unwrap();
    (project, part)
}

fn instance(project: &Project) -> &Instance {
    project.assemblies[0].instances.iter().find(|instance| instance.id == INSTANCE).unwrap()
}

#[test]
fn t_doc_52_another_part_takes_the_place_of_one() {
    let (before, part) = with_another_part("Lid");
    let after = apply(&before, &exchange(INSTANCE, part)).unwrap();
    let old = instance(&before);
    assert_eq!(*instance(&after), Instance { member: Member::Part(part), ..old.clone() }, "ID, name and place stay");
    let mut others = after.clone();
    others.assemblies[0].instances = before.assemblies[0].instances.clone();
    assert_eq!(others, before, "nothing else changes, not even the joints");
    assert_eq!(files::from_files(&files::to_files(&after)).unwrap(), after);
}

#[test]
fn t_doc_52_a_name_that_was_made_from_that_of_the_part_follows() {
    let (project, lid) = with_another_part("Lid");
    let named = |name: &str| Instance {
        id: InstanceId::new(),
        name: name.into(),
        member: Member::Part(PART),
        grounded: false,
        placement: Transform::IDENTITY,
    };
    let own = project.part(PART).unwrap().name.clone();
    let cases =
        [("", "Lid 1"), (own.as_str(), "Lid 1"), ("Holder 3", "Holder 3"), ("Left", "Left"), ("Lid 1", "Lid 1")];
    for (name, expected) in cases {
        let added = named(name);
        let id = added.id;
        let project = apply(&project, &Command::AddInstance { assembly: ASSEMBLY, instance: added }).unwrap();
        let after = apply(&project, &exchange(id, lid)).unwrap();
        assert_eq!(after.assemblies[0].instances.last().unwrap().name, expected, "{name}");
    }

    let first = named("Lid 1");
    let second = named("");
    let mut project = project;
    for instance in [first, second.clone()] {
        project = apply(&project, &Command::AddInstance { assembly: ASSEMBLY, instance }).unwrap();
    }
    let after = apply(&project, &exchange(second.id, lid)).unwrap();
    assert_eq!(after.assemblies[0].instances.last().unwrap().name, "Lid 2", "the first number that is free");
}

#[test]
fn t_doc_52_what_cannot_be_exchanged_is_refused() {
    let (project, part) = with_another_part("Lid");
    let refused = |command: &Command| apply(&project, command).unwrap_err().to_string();
    let missing = |what: &str, error: String| assert!(error.contains(what) && error.contains("not"), "{error}");
    missing("part", refused(&exchange(INSTANCE, PartId::new())));
    missing("instance", refused(&exchange(InstanceId::new(), part)));
    missing("assembly", refused(&Command::ExchangePart { assembly: AssemblyId::new(), instance: INSTANCE, part }));
    let same = refused(&exchange(INSTANCE, PART));
    assert!(same.contains("is the one that is there already"), "{same}");

    let project = electronic_project();
    let shown = Instance {
        id: InstanceId::new(),
        name: String::new(),
        member: Member::Board(project.boards[0].id),
        grounded: false,
        placement: Transform::IDENTITY,
    };
    let id = shown.id;
    let project = apply(&project, &Command::AddInstance { assembly: ASSEMBLY, instance: shown }).unwrap();
    let error = apply(&project, &exchange(id, PART)).unwrap_err().to_string();
    assert!(error.contains("shows a board"), "{error}");
}

#[test]
fn t_doc_52_a_part_that_was_deleted_can_be_exchanged_too() {
    let (project, part) = with_another_part("Lid");
    let project = apply(&project, &Command::DeletePart { part: PART }).unwrap();
    let after = apply(&project, &exchange(INSTANCE, part)).unwrap();
    assert_eq!(*instance(&after), Instance { member: Member::Part(part), ..instance(&project).clone() });
}

#[test]
fn t_doc_52_a_number_at_the_end_is_told_from_the_name() {
    let cases = [
        ("Screw 3", "Screw"),
        ("Screw", "Screw"),
        ("Screw m3x8", "Screw m3x8"),
        ("M3 x 8 12", "M3 x 8"),
        ("", ""),
        ("Screw ", "Screw "),
    ];
    for (name, expected) in cases {
        assert_eq!(without_number(name), expected, "{name:?}");
    }
    assert_eq!(next_name("Screw", ["Screw 1", "Screw 3"].into_iter()), "Screw 2");
}
