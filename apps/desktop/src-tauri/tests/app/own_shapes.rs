//! A STEP file on its way from the user to a footprint, and how they correct its place.

use std::{path::PathBuf, sync::Arc};

use allsmith_desktop_lib::exchange::add_shape_as_user;
use allsmith_doc_model::FootprintId;
use allsmith_electronics_model::{ShapeOrigin, testing::Sample};
use allsmith_session::{ErrorCode, PlacedShape, SessionError, testing::samples::electronics};
use serde_json::{Value, json};

use crate::support::Rig;

const SWITCH: &str = "switch.step";

/// The rig with a board on which two resistors stand.
struct Bench {
    rig: Rig,
    resistor: FootprintId,
}

impl Bench {
    fn new() -> Self {
        let rig = Rig::new();
        let sample = Sample::new().with("R", &["R1", "R2"]);
        let commands = electronics(&sample, sample.board());
        rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
        rig.repository.add_external(SWITCH, "a switch");
        let project = Arc::clone(&rig.window.session().snapshot().project);
        let resistor = project.footprints.iter().find(|footprint| footprint.name == "R_0603").unwrap().id;
        Self { rig, resistor }
    }

    fn add(&self, footprint: FootprintId, file: Option<&str>) -> Result<Option<PlacedShape>, SessionError> {
        add_shape_as_user(&self.rig.window.session(), footprint, || Ok(file.map(PathBuf::from)))
    }

    /// Of the resistor, as the window sees them.
    fn shapes(&self) -> Value {
        let project = self.rig.snapshot()["project"].take();
        let footprints = project["footprints"].as_array().unwrap();
        let is_resistor = |footprint: &&Value| footprint["id"] == json!(self.resistor);
        footprints.iter().find(is_resistor).unwrap()["models"].clone()
    }
}

#[test]
fn t_shell_52_the_file_that_the_user_picks_becomes_a_shape_in_one_step_of_theirs() {
    let bench = Bench::new();
    let before = bench.shapes();
    let heard = bench.rig.window.heard("session");
    let added = bench.add(bench.resistor, Some(SWITCH)).unwrap().unwrap();

    let shape = bench.shapes()[added.index].take();
    assert_eq!(shape["file"], SWITCH);
    let origin = ShapeOrigin::File { source: String::new(), license: String::new() };
    assert_eq!(shape["origin"], json!(origin), "nobody has said where it is from");
    let told = heard.lock().unwrap();
    let changes: Vec<&Value> = told.iter().filter(|event| event["type"] == "changed").collect();
    assert_eq!(changes.len(), 1, "{told:?}");
    assert_eq!((&changes[0]["actor"], &changes[0]["label"]), (&json!("user"), &json!("Add 3D shape")));
    drop(told);

    bench.rig.window.call("change_undo", json!({}));
    assert_eq!(bench.shapes(), before);
}

#[test]
fn t_shell_52_nothing_happens_without_a_file_and_refusals_say_why() {
    let bench = Bench::new();
    let before = bench.rig.snapshot();
    assert_eq!(bench.add(bench.resistor, None).unwrap(), None);
    for (footprint, file) in [(bench.resistor, "gone.step"), (FootprintId::new(), SWITCH)] {
        let refused = bench.add(footprint, Some(file)).unwrap_err();
        assert_eq!(refused.code, ErrorCode::NotFound, "{refused}");
        assert!(!refused.message.is_empty());
    }
    assert_eq!(bench.rig.snapshot(), before);
}

#[test]
fn t_shell_52_without_an_open_project_nobody_is_asked_for_a_file() {
    let refused = Rig::closed(false).window.refusal("exchange_add_shape", json!({ "footprint": FootprintId::new() }));
    assert_eq!((&refused["code"], &refused["message"]), (&json!("NOT_FOUND"), &json!("no project is open")));
}

#[test]
fn t_shell_63_a_shape_goes_on_to_its_next_place_or_turns_about_an_axis() {
    let bench = Bench::new();
    let added = bench.add(bench.resistor, Some(SWITCH)).unwrap().unwrap();
    let request = |index: usize, about: Value| json!({ "footprint": bench.resistor, "index": index, "about": about });
    let next = bench.rig.window.call("exchange_turn_shape", request(added.index, Value::Null));
    assert_eq!((&next["index"], &next["places"][0]), (&json!(added.index), &json!(added.places[1])));

    let heard = bench.rig.window.heard("session");
    let turned = bench.rig.window.call("exchange_turn_shape", request(added.index, json!("z")));
    let shape = bench.shapes()[added.index].take();
    for field in ["offset", "rotation", "scale"] {
        assert_eq!(shape[field], turned["places"][0][field], "{field}");
    }
    let told = heard.lock().unwrap();
    let changes: Vec<&Value> = told.iter().filter(|event| event["type"] == "changed").collect();
    assert_eq!(
        (changes.len(), &changes[0]["actor"], &changes[0]["label"]),
        (1, &json!("user"), &json!("Turn 3D shape"))
    );
    drop(told);

    let before = bench.rig.snapshot();
    let refused = bench.rig.window.refusal("exchange_turn_shape", request(added.index + 1, Value::Null));
    assert_eq!((&refused["code"], bench.rig.snapshot()), (&json!("NOT_FOUND"), before));
}
