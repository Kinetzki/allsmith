//! A tool draws a whole sketch, and the project gets there by edits.

use allsmith_doc_model::{Command, ConstraintRule, Feature, FeatureKind, PartId, Project, Sketch, SketchEdit, apply};
use allsmith_sketch_tools::{Drawn, SketchTool};

use crate::common::Drawing;

/// The sketch after the edits, as the project carries them out.
#[track_caller]
pub fn applied(sketch: &Sketch, edits: Vec<SketchEdit>) -> Sketch {
    let (part, step) = (PartId::new(), Feature::new(FeatureKind::Sketch { sketch: sketch.clone() }));
    let id = step.id;
    let commands = [
        Command::AddPart { id: part, name: "Part".into() },
        Command::AddFeature { part, feature: step, after: None },
        Command::EditSketch { part, sketch: id, edits },
    ];
    let project = commands.iter().fold(Project::new("Test"), |project, command| {
        apply(&project, command).unwrap_or_else(|error| panic!("{error}: {command:?}"))
    });
    let FeatureKind::Sketch { sketch } = &project.parts[0].features[0].kind else { panic!("no sketch") };
    sketch.clone()
}

/// Whether both have the same entities and rules, in whatever order.
pub fn are_equal(one: &Sketch, other: &Sketch) -> bool {
    let sorted = |sketch: &Sketch| {
        let (mut entities, mut rules) = (sketch.entities.clone(), sketch.constraints.clone());
        entities.sort_by_key(|entity| entity.id);
        rules.sort_by_key(|constraint| constraint.id);
        (entities, rules)
    };
    sorted(one) == sorted(other)
}

#[test]
fn t_sktool_06_the_edits_keep_what_the_tool_did_not_touch() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.outline(&[[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]);
    let level = drawing.rule(ConstraintRule::Horizontal { line: lines[0] });
    let drawn = drawing.with(SketchTool::RoundCorner { point: points[1], radius: 5.0 });
    let edits = drawn.edits(&drawing.0);
    let reshaped: Vec<_> = edits
        .iter()
        .filter_map(|edit| match edit {
            SketchEdit::Reshape { entity, .. } => Some(*entity),
            _ => None,
        })
        .collect();
    assert_eq!(reshaped, lines[..2]);
    assert!(!edits.contains(&SketchEdit::RemoveConstraint { constraint: level }));
    assert!(are_equal(&applied(&drawing.0, edits), &drawn.sketch));
}

#[test]
fn t_sktool_06_nothing_to_change_makes_no_edits() {
    let mut drawing = Drawing::new();
    drawing.outline(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]]);
    let same = Drawn { sketch: drawing.0.clone(), dropped: vec![] };
    assert_eq!(same.edits(&drawing.0), []);
}
