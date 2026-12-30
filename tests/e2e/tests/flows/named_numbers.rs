//! Parts that follow named numbers, on real geometry.

use std::path::Path;

use allsmith_doc_model::{Command, FeatureKind, NumberEdit, files::from_files};
use allsmith_project_store::{FolderRepository, ProjectRepository};
use allsmith_session::{
    Actor, ErrorCode, HostMode,
    testing::samples::{BoxPart, box_part},
};
use serde_json::json;

use crate::support::{add, agent::Agent, assert_near, body, open, resize, user};

const SIZE: [f64; 3] = [40.0, 30.0, 20.0];

fn wall(formula: &str) -> Command {
    let edit = NumberEdit::Set { name: "wall".into(), formula: formula.into(), note: None };
    Command::EditNumbers { edits: vec![edit] }
}

/// The command with a formula for one number of its step.
fn following(mut command: Command, place: &str, formula: &str) -> Command {
    let wanted = [(place.to_owned(), formula.to_owned())].into();
    match &mut command {
        Command::AddFeature { feature, .. } => feature.formulas = wanted,
        Command::EditFeature { formulas, .. } => *formulas = Some(wanted),
        other => panic!("{other:?} changes no step"),
    }
    command
}

/// What an open box with these walls holds in material, and its lid.
fn volumes(wall: f64) -> [f64; 2] {
    let [x, y, z] = SIZE;
    [x * y * z - (x - 2.0 * wall) * (y - 2.0 * wall) * (z - wall), x * y * wall]
}

#[test]
fn t_seam_111_a_box_and_its_lid_follow_the_thickness_of_the_walls() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    user(&session, vec![wall("2")]).unwrap();
    let [case, lid] = ["Case", "Lid"].map(|name| box_part(name, SIZE));
    user(&session, [case.commands.clone(), lid.commands.clone()].concat()).unwrap();
    let top = body(&session, case.part).faces.into_iter().find(|face| face.reference.name.ends_with("/cap/end"));
    let openings = vec![top.unwrap().reference];
    let (_, hollow) = add(case.part, FeatureKind::Shell { openings, thickness: 1.0, outward: false });
    let commands = vec![following(hollow, "thickness", "wall"), following(resize(&lid, 1.0), "distance", "wall")];
    user(&session, commands).unwrap();
    let assert_walls = |wall: f64| {
        let made = [&case, &lid].map(|part: &BoxPart| body(&session, part.part).volume);
        made.into_iter().zip(volumes(wall)).for_each(|(made, expected)| assert_near(made, expected));
    };
    assert_walls(2.0);

    user(&session, vec![wall("3")]).unwrap();
    assert_walls(3.0);
    let before = session.snapshot().revision;
    let refused = user(&session, vec![wall("16")]).unwrap_err();
    assert_eq!(refused.code, ErrorCode::BuildFailed, "{refused}");
    assert_eq!(session.snapshot().revision, before);
    assert_walls(3.0);
    session.undo(Actor::User, None).unwrap();
    assert_walls(2.0);
}

/// The numbers with their results, and how high the only part is, as they are on the disk.
fn saved(folder: &Path) -> (Vec<(String, f64)>, f64) {
    let files = FolderRepository::open(folder).unwrap().load().unwrap().unwrap();
    let project = from_files(&files).unwrap();
    let numbers = project.numbers.iter().map(|number| (number.name.clone(), number.value)).collect();
    let height = project.parts[0].features.iter().find_map(|step| match step.kind {
        FeatureKind::Extrude { distance, .. } => Some(distance),
        _ => None,
    });
    (numbers, height.unwrap())
}

#[test]
fn t_e2e_61_an_agent_changes_a_part_through_its_numbers() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let set = |name: &str, formula: &str| json!({ "type": "set", "name": name, "formula": formula });
    let edits = json!([set("height", "10"), set("width", "4 * height")]);
    agent.change("edit_numbers", json!({ "edits": edits }));
    let part = agent.change("add_part", json!({ "name": "Block" }))["part"].clone();
    let base = json!([{ "type": "rectangle", "label": "base", "min": [0, 0], "max": [30, 20] }]);
    let drawn = agent.change("add_sketch", json!({ "part": part, "plane": { "type": "xy" }, "shapes": base }));
    let follow =
        json!([{ "type": "set_constraint_formula", "constraint": drawn["ids"]["base.width"], "formula": "width" }]);
    agent.change("edit_sketch", json!({ "part": part, "sketch": drawn["sketch"], "edits": follow }));
    let kind = json!({ "type": "extrude", "sketch": drawn["sketch"], "distance": 1 });
    agent.change("add_feature", json!({ "part": part, "kind": kind, "formulas": { "distance": "height" } }));
    let volume = |agent: &mut Agent| {
        agent.read("get_topology", json!({ "part": part }))["bodies"][0]["volume"].as_f64().unwrap()
    };
    assert_near(volume(&mut agent), 40.0 * 20.0 * 10.0);

    let changed = agent.change("edit_numbers", json!({ "edits": [set("height", "1/2 in")] }));
    assert_eq!(changed["numbers"], json!({ "height": 12.7, "width": 50.8 }));
    assert_eq!(changed["followed"]["total"], 2);
    assert_near(volume(&mut agent), 50.8 * 20.0 * 12.7);
    agent.change("undo", json!({}));
    assert_near(volume(&mut agent), 40.0 * 20.0 * 10.0);

    agent.change("edit_numbers", json!({ "edits": [set("height", "15")] }));
    agent.client.finish();
    let numbers = vec![("height".to_owned(), 15.0), ("width".to_owned(), 60.0)];
    assert_eq!(saved(folder.path()), (numbers, 15.0));
}
