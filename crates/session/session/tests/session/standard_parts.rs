//! T-SESSION-115: standard parts are made once, as ordinary parts.

use allsmith_doc_model::{Color, Command, FeatureKind, Part, PartId};
use allsmith_session::{Actor, ErrorCode, MadePart, SessionError, StandardKind, StandardPartRequest};
use serde_json::json;

use crate::common::{Rig, code};

fn wish(kind: StandardKind, size: &str, length: Option<f64>) -> StandardPartRequest {
    StandardPartRequest { actor: Actor::User, base_revision: None, kind, size: size.to_owned(), length }
}

fn screw(rig: &Rig, length: f64) -> MadePart {
    rig.session.add_standard_part(wish(StandardKind::CapScrew, "M3", Some(length))).unwrap()
}

fn part(rig: &Rig, id: PartId) -> Part {
    rig.session.snapshot().project.part(id).unwrap().clone()
}

#[test]
fn t_session_115_a_standard_part_is_an_ordinary_part_in_one_undo_step() {
    let rig = Rig::app();
    let made = screw(&rig, 10.0);
    assert!(made.is_new && made.outcome.failures.is_empty());

    let snapshot = rig.session.snapshot();
    let screw = part(&rig, made.part);
    assert_eq!(screw.name, "Cap screw M3 × 10 (ISO 4762)");
    assert_eq!(screw.material.unwrap().name, "Steel");
    let steps: Vec<&str> = screw.features.iter().map(|feature| feature.name.as_str()).collect();
    assert_eq!(steps, ["Shank outline", "Shank", "Head outline", "Head", "Socket outline", "Socket"]);
    assert_eq!(snapshot.undo.as_ref().unwrap().label, "Add standard part");

    rig.session.undo(Actor::User, None).unwrap();
    assert!(rig.session.snapshot().project.parts.is_empty());
}

#[test]
fn t_session_115_the_same_part_is_not_made_twice() {
    let rig = Rig::app();
    let first = screw(&rig, 10.0);
    let again = screw(&rig, 10.0);
    assert_eq!((again.part, again.is_new), (first.part, false));
    assert_eq!((again.outcome.revision, again.outcome.changed), (first.outcome.revision, vec![]));

    let longer = screw(&rig, 12.0);
    assert!(longer.is_new && longer.part != first.part);
    assert_eq!(rig.session.snapshot().project.parts.len(), 2);
}

#[test]
fn t_session_115_a_part_that_was_changed_is_left_alone() {
    let edits: [fn(&Part) -> Command; 3] = [
        |part| Command::SetPartLook { part: part.id, color: Some(Color([0, 0, 0])), material: part.material.clone() },
        |part| Command::RenamePart { part: part.id, name: "Screw of the lid".to_owned() },
        |part| {
            let shank = &part.features[1];
            let FeatureKind::Extrude { sketch, direction, operation, .. } = shank.kind.clone() else {
                panic!("the shank is extruded")
            };
            let kind =
                FeatureKind::Extrude { sketch, distance: 11.0, direction, until: None, other_side: None, operation };
            Command::EditFeature { part: part.id, feature: shank.id, kind, formulas: None }
        },
    ];
    for edit in edits {
        let rig = Rig::app();
        let first = screw(&rig, 10.0).part;
        rig.user(vec![edit(&part(&rig, first))]).unwrap();
        let changed = part(&rig, first);
        let second = screw(&rig, 10.0);
        assert!(second.is_new && second.part != first);
        assert_eq!(part(&rig, first), changed);
    }
}

#[test]
fn t_session_115_what_does_not_exist_is_refused_and_changes_nothing() {
    let rig = Rig::app();
    let refused = |wish| {
        let SessionError { code, message, details } = rig.session.add_standard_part(wish).unwrap_err();
        assert_eq!(code, ErrorCode::InvalidArgs);
        (message, details)
    };
    let (message, details) = refused(wish(StandardKind::Nut, "M7", None));
    assert_eq!(message, "size has to be one of M1.6, M2, M2.5, M3, M4, M5, M6, M8, M10 for a nut");
    assert_eq!(details, json!({ "field": "size" }));
    let (_, details) = refused(wish(StandardKind::CapScrew, "M3", Some(0.0)));
    assert_eq!(details, json!({ "field": "length" }));
    assert!(rig.session.snapshot().project.parts.is_empty());
}

#[test]
fn t_session_115_an_agent_has_to_know_the_project_and_can_do_it_in_a_script() {
    let rig = Rig::app();
    let by_agent = |base_revision| StandardPartRequest {
        actor: Actor::Agent,
        base_revision,
        ..wish(StandardKind::Nut, "m3", None)
    };
    assert_eq!(code(rig.session.add_standard_part(by_agent(Some(99)))), ErrorCode::StaleRevision);

    let revision = rig.session.snapshot().revision;
    let ((first, second), _) = rig
        .session
        .transaction(Actor::Agent, Some(revision), "Nuts", |transaction| {
            let first = transaction.add_standard_part(StandardKind::Nut, "M3", None)?;
            Ok((first, transaction.add_standard_part(StandardKind::Nut, "M3", None)?))
        })
        .unwrap();
    assert_eq!((first.is_new, second.is_new, second.part), (true, false, first.part));
    assert_eq!(rig.session.snapshot().project.parts.len(), 1);
}
