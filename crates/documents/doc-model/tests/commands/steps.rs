//! Steps that are switched off or moved, and parts that are duplicated.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::*;
use uuid::Uuid;

use crate::common::*;

const TOP: u128 = 3;
const CUT: u128 = 4;
const ROUND: u128 = 5;
const TOWER_SKETCH: u128 = 6;
const TOWER: u128 = 7;
const JOINED: u128 = 8;
const DRILLED: u128 = 9;
const ROW: u128 = 10;
const COPY: PartId = PartId(Uuid::from_u128(0x5eed_0000_4000_8000_0000_0000_1001));

fn on(plane: PlaneRef) -> FeatureKind {
    FeatureKind::Sketch { sketch: Sketch { plane, ..sketch() } }
}

fn pushed(sketch: u128, operation: BodyOperation) -> FeatureKind {
    let direction = ExtrudeDirection::Normal;
    FeatureKind::Extrude {
        sketch: feature_id(sketch),
        distance: 5.0,
        direction,
        until: None,
        other_side: None,
        operation,
    }
}

/// A block with a pocket and a rounded edge, and a tower that is joined to it and drilled.
fn ten_steps() -> Project {
    let hole = FeatureKind::Hole {
        sketch: feature_id(TOWER_SKETCH),
        diameter: 3.0,
        depth: HoleDepth::Through,
        style: HoleStyle::Simple,
        thread: None,
        target: None,
    };
    let joined = FeatureKind::Boolean { target: body(2), tools: vec![body(TOWER)], operation: BooleanOperation::Union };
    let row = FeatureKind::LinearPattern {
        source: vec![feature_id(DRILLED)],
        axis: AxisRef::X,
        spacing: 5.0,
        count: 3,
        second: None,
    };
    let steps = vec![
        feature(SKETCH, "Outline", on(PlaneRef::Xy { offset: 0.0 })),
        feature(2, "Block", pushed(SKETCH, BodyOperation::NewBody)),
        feature(TOP, "Pocket outline", on(PlaneRef::on(face(2)))),
        feature(CUT, "Pocket", pushed(TOP, BodyOperation::Cut { target: None })),
        feature(ROUND, "Round", FeatureKind::Fillet { edges: vec![edge(2)], radius: 1.0 }),
        feature(TOWER_SKETCH, "Tower outline", on(PlaneRef::Xy { offset: 0.0 })),
        feature(TOWER, "Tower", pushed(TOWER_SKETCH, BodyOperation::NewBody)),
        feature(JOINED, "Joined", joined),
        feature(DRILLED, "Drilled", hole),
        feature(ROW, "Row", row),
    ];
    let part = Part { features: steps, ..Part::new(PART, "Lid") };
    Project { parts: vec![part], ..Project::new("Test") }
}

fn moved(project: &Project, step: u128, before: Option<u128>) -> Result<Project, DocError> {
    let (feature, before) = (feature_id(step), before.map(feature_id));
    apply(project, &Command::MoveFeature { part: PART, feature, before })
}

fn order(project: &Project) -> Vec<u128> {
    project.parts[0].features.iter().map(|step| step.id.0.as_u128()).collect()
}

fn duplicated(project: &Project, part: PartId, id: PartId, name: &str) -> Result<Project, DocError> {
    apply(project, &Command::DuplicatePart { part, id, name: name.into() })
}

/// The ids in a part, in the order in which they first stand in its text.
fn ids(text: &str) -> Vec<Uuid> {
    let words = text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'));
    let mut known = BTreeSet::new();
    words.filter_map(|word| word.parse().ok()).filter(|id| known.insert(*id)).collect()
}

#[test]
fn t_doc_48_a_step_is_switched_off_and_nothing_else_changes() {
    let before = ten_steps();
    for step in 0..10 {
        let feature = before.parts[0].features[step].id;
        let switch = |project: &Project, off| apply(project, &Command::SwitchFeature { part: PART, feature, off });

        let mut expected = before.clone();
        expected.parts[0].features[step].off = true;
        let off = switch(&before, true).unwrap();
        assert_eq!(off, expected);
        assert_eq!(files::from_files(&files::to_files(&off)).unwrap(), off);
        assert_eq!(switch(&off, false).unwrap(), before);
    }
    let text = serde_json::to_string(&before.parts[0]).unwrap();
    assert!(!text.contains("\"off\""), "parts without such steps are written as before");
}

#[test]
fn t_doc_48_an_edit_leaves_a_step_switched_off() {
    let feature = feature_id(2);
    let off = apply(&ten_steps(), &Command::SwitchFeature { part: PART, feature, off: true }).unwrap();
    let kind = FeatureKind::Extrude {
        sketch: feature_id(SKETCH),
        distance: 7.0,
        direction: ExtrudeDirection::Normal,
        until: None,
        other_side: None,
        operation: BodyOperation::NewBody,
    };
    let edited = apply(&off, &Command::EditFeature { part: PART, feature, kind, formulas: None }).unwrap();
    assert!(edited.parts[0].features[1].off);
}

#[test]
fn t_doc_48_a_step_moves_and_the_others_keep_their_order() {
    let before = ten_steps();
    for (step, to, expected) in [
        (TOWER_SKETCH, Some(SKETCH), [6, 1, 2, 3, 4, 5, 7, 8, 9, 10]),
        (ROUND, Some(CUT), [1, 2, 3, 5, 4, 6, 7, 8, 9, 10]),
        (ROUND, None, [1, 2, 3, 4, 6, 7, 8, 9, 10, 5]),
        (ROW, None, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
        (CUT, Some(ROUND), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]),
    ] {
        let after = moved(&before, step, to).unwrap();
        assert_eq!(order(&after), expected);
        assert!(before.parts[0].features.iter().all(|step| after.parts[0].features.contains(step)));
        assert_eq!(files::from_files(&files::to_files(&after)).unwrap(), after);
    }
}

#[test]
fn t_doc_48_a_step_does_not_move_across_one_that_it_needs_or_that_needs_it() {
    let before = ten_steps();
    let early_tower = moved(&before, TOWER_SKETCH, Some(SKETCH)).unwrap();
    for (project, step, to, reason) in [
        (&before, 2, Some(SKETCH), "it has to stay behind Outline, which it needs"),
        (&before, SKETCH, None, "it has to stay before Block, which needs it"),
        (&before, TOP, Some(SKETCH), "it has to stay behind Block, which it needs"),
        (&before, ROUND, Some(2), "it has to stay behind Block, which it needs"),
        (&before, ROW, Some(DRILLED), "it has to stay behind Drilled, which it needs"),
        (&before, JOINED, None, "it has to stay before Drilled, which needs it"),
        (&before, DRILLED, Some(JOINED), "it has to stay behind Joined, which it needs"),
        (&early_tower, TOWER, Some(CUT), "Pocket would then work on another body"),
        (&before, CUT, Some(JOINED), "Pocket would then work on another body"),
        (&before, ROUND, Some(ROUND), "must be another step"),
    ] {
        let refused = moved(project, step, to).unwrap_err();
        assert_eq!(refused, DocError::InvalidArgs { field: "before".into(), reason: reason.into() });
    }
    for (step, to) in [(99, None), (ROUND, Some(99))] {
        let refused = moved(&before, step, to).unwrap_err();
        assert_eq!(refused, DocError::NotFound { what: "feature", id: feature_id(99).to_string() });
    }
}

#[test]
fn t_doc_48_a_step_that_lost_what_it_needs_can_still_be_moved() {
    let without = apply(&ten_steps(), &Command::DeleteFeature { part: PART, feature: feature_id(2) }).unwrap();
    assert_eq!(order(&moved(&without, ROUND, None).unwrap()), [1, 3, 4, 6, 7, 8, 9, 10, 5]);
}

#[test]
fn t_doc_48_a_copy_has_ids_of_its_own_and_is_equal_otherwise() {
    let mut project = full_project();
    let original = &mut project.parts[0];
    original.left_out_of_export = true;
    original.features[4].off = true;
    original.features[2].formulas = [("distance".to_owned(), "2 * 5.25".to_owned())].into();

    let twice = duplicated(&project, PART, COPY, "").unwrap();
    let copy_of_copy = PartId::new();
    let twice = duplicated(&twice, COPY, copy_of_copy, " Cover ").unwrap();
    assert_eq!(twice.parts.iter().map(|part| part.id).collect::<Vec<_>>(), [PART, COPY, copy_of_copy]);
    assert_eq!(twice.parts.iter().map(|part| &*part.name).collect::<Vec<_>>(), ["Gehäuse", "Gehäuse copy", "Cover"]);
    assert_eq!(twice.parts[0], project.parts[0]);
    assert_eq!(files::from_files(&files::to_files(&twice)).unwrap(), twice);

    let texts = [0, 1, 2].map(|part| serde_json::to_string(&twice.parts[part].features).unwrap());
    let [original, copy, last] = [0, 1, 2].map(|part| ids(&texts[part]));
    let all: BTreeSet<_> = [&original, &copy, &last].into_iter().flatten().collect();
    assert_eq!(all.len(), 3 * original.len(), "no two of them share an id");
    for (part, ids) in [(1, &copy), (2, &last)] {
        let back: BTreeMap<_, _> = ids.iter().zip(&original).collect();
        let text =
            back.iter().fold(texts[part].clone(), |text, (id, was)| text.replace(&id.to_string(), &was.to_string()));
        assert_eq!(text, texts[0]);
        let of_part = &twice.parts[part];
        assert!(of_part.left_out_of_export && of_part.features[4].off);
    }
}

#[test]
fn t_doc_48_what_a_step_lost_stays_lost_in_the_copy() {
    let without = apply(&ten_steps(), &Command::DeleteFeature { part: PART, feature: feature_id(2) }).unwrap();
    let after = duplicated(&without, PART, COPY, "").unwrap();
    let FeatureKind::Fillet { edges, .. } = &after.parts[1].features[3].kind else { panic!("not the fillet") };
    assert_eq!(edges, &[edge(2)]);
}

#[test]
fn t_doc_48_both_follow_a_named_number() {
    let set = |formula: &str| Command::EditNumbers {
        edits: vec![NumberEdit::Set { name: "wall".into(), formula: formula.into(), note: None }],
    };
    let mut project = apply(&ten_steps(), &set("2")).unwrap();
    project.parts[0].features[1].formulas = [("distance".to_owned(), "wall * 3".to_owned())].into();
    let project = duplicated(&project, PART, COPY, "").unwrap();
    let project = apply(&project, &set("4")).unwrap();
    for part in &project.parts {
        let FeatureKind::Extrude { distance, .. } = part.features[1].kind else { panic!("not the block") };
        assert_eq!(distance, 12.0);
    }
}

#[test]
fn t_doc_48_copies_get_names_of_their_own() {
    let mut project = ten_steps();
    let next = |project: &mut Project, of: usize| {
        let part = project.parts[of].id;
        *project = duplicated(project, part, PartId::new(), "").unwrap();
        project.parts[of + 1].name.clone()
    };
    assert_eq!(next(&mut project, 0), "Lid copy");
    assert_eq!(next(&mut project, 0), "Lid copy 2");
    assert_eq!(next(&mut project, 1), "Lid copy 3", "a copy of a copy");
    for (name, copy) in [
        ("Photo copy stand", "Photo copy stand copy"),
        ("Lid copy x", "Lid copy x copy"),
        ("copy", "copy copy"),
        (&*"Ü".repeat(200), &*format!("{} copy", "Ü".repeat(195))),
    ] {
        let mut project = apply(&ten_steps(), &Command::RenamePart { part: PART, name: name.into() }).unwrap();
        assert_eq!(next(&mut project, 0), copy);
    }
}

#[test]
fn t_doc_48_a_copy_is_the_same_each_time_and_refused_if_it_cannot_be() {
    let project = full_project();
    assert_eq!(duplicated(&project, PART, COPY, "").unwrap(), duplicated(&project, PART, COPY, "").unwrap());
    let taken = duplicated(&project, PART, PART, "").unwrap_err();
    assert!(matches!(&taken, DocError::InvalidArgs { field, .. } if field == "id"), "{taken}");
    let nameless = duplicated(&project, PART, COPY, &"x".repeat(201)).unwrap_err();
    assert!(matches!(&nameless, DocError::InvalidArgs { field, .. } if field == "name"), "{nameless}");
    let missing = duplicated(&project, COPY, PartId::new(), "").unwrap_err();
    assert_eq!(missing, DocError::NotFound { what: "part", id: COPY.to_string() });
}
