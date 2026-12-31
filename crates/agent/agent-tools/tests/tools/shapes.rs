//! 3D shapes that an agent puts on footprints.

use allsmith_doc_model::Command;
use allsmith_electronics_model::{ComponentModel, FootprintEdit};
use allsmith_session::{Actor, ChangeRequest, HostMode};
use serde_json::{Value, json};

use crate::{
    electronics::{place, two_resistors},
    support::Bench,
};

const RESISTOR: &str = "Resistor_SMD:R_0603_1608Metric";

/// Two resistors on a board, and a STEP file in the folder of the project.
fn with_file(host: HostMode) -> Bench {
    let bench = Bench::hosted_by(host);
    let board = two_resistors(&bench).board;
    bench.change("edit_board", json!({ "board": board, "edits": [place("R1", [10.0, 15.0])] }));
    bench.repository.add_external("vendor/resistor.step", "solid");
    bench
}

/// Puts it on the footprint and returns the reply.
fn add(bench: &Bench) -> Value {
    let arguments = json!({ "footprint": RESISTOR, "path": "vendor/resistor.step", "source": "its maker" });
    bench.change("add_shape", arguments)
}

fn shapes(bench: &Bench) -> Value {
    json!(bench.snapshot().project.footprints[0].models)
}

fn correction(edits: Value) -> Value {
    json!({ "kind": "footprint", "name": RESISTOR, "edits": edits })
}

#[test]
fn t_tools_85_a_file_of_the_project_goes_on_a_footprint_and_the_reply_says_how_it_stands() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = with_file(host);
        let (revision, before) = (bench.revision(), shapes(&bench).as_array().unwrap().len());
        let from = json!({ "type": "file", "source": "https://example.com/r0603", "license": "CC0" });
        let mut arguments = json!({ "footprint": RESISTOR, "path": "vendor/resistor.step" });
        for field in ["source", "license"] {
            arguments[field] = from[field].clone();
        }
        let added = bench.change("add_shape", arguments);
        assert_eq!((&added["revision"], &added["problems"]), (&json!(revision + 1), &json!([])), "{added}");
        assert_eq!(
            (&added["shape"], &added["used_by"]),
            (&json!(before), &json!({ "total": 2, "first": ["R1", "R2"] }))
        );

        let shapes = shapes(&bench);
        assert_eq!(shapes.as_array().unwrap().len(), before + 1, "beside those that were there");
        let shape = &shapes[before];
        assert_eq!((&shape["file"], &shape["origin"]), (&json!("resistor.step"), &from));
        for field in ["offset", "rotation", "scale"] {
            assert_eq!(added["place"][field], shape[field], "{field}: {added}");
        }
        let others = added["other_places"].as_array().unwrap();
        assert_eq!(others.len(), 5);
        assert!(!others.contains(&added["place"]), "{added}");

        bench.change("undo", json!({}));
        assert_eq!(self::shapes(&bench).as_array().unwrap().len(), before);
    }
}

#[test]
fn t_tools_85_what_is_missing_or_unknown_never_reaches_the_session() {
    let bench = with_file(HostMode::App);
    let whole = json!({ "footprint": RESISTOR, "path": "vendor/resistor.step", "base_revision": bench.revision() });
    let without = |field: &str| {
        let mut arguments = whole.clone();
        arguments.as_object_mut().unwrap().remove(field);
        arguments
    };
    let mut unknown = whole.clone();
    unknown["place"] = json!([0, 0, 0]);
    let before = bench.state();
    for (arguments, expected) in [
        (without("base_revision"), "missing field `base_revision`"),
        (without("path"), "give either `path` or `similar`"),
        (without("footprint"), "missing field `footprint`"),
        (unknown, "unknown field `place`"),
    ] {
        let refused = bench.call("add_shape", arguments).unwrap_err();
        assert_eq!(refused.code, "INVALID_ARGS", "{refused}");
        assert!(refused.message.contains(expected), "{refused}");
    }
    assert_eq!(bench.state(), before);
}

#[test]
fn a_shape_needs_a_footprint_of_the_project_and_a_file_in_its_folder() {
    let bench = with_file(HostMode::App);
    let refused =
        |footprint: &str, path: &str| bench.refused("add_shape", json!({ "footprint": footprint, "path": path })).code;
    assert_eq!(refused("Resistor_SMD:R_0805_2012Metric", "vendor/resistor.step"), "NOT_FOUND");
    assert_eq!(refused(RESISTOR, "vendor/missing.step"), "NOT_FOUND");
    assert_eq!(refused(RESISTOR, "../resistor.step"), "PATH_OUTSIDE_PROJECT");
}

#[test]
fn t_tools_123_a_shape_goes_on_to_its_next_place_or_turns_about_an_axis() {
    let bench = with_file(HostMode::App);
    let added = add(&bench);
    let turn = |more: Value| {
        let mut arguments = json!({ "footprint": RESISTOR });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let revision = bench.revision();
        let turned = bench.change("turn_shape", arguments);
        for (field, expected) in
            [("revision", &json!(revision + 1)), ("shape", &json!(0)), ("used_by", &added["used_by"])]
        {
            assert_eq!(turned[field], *expected, "{field}: {turned}");
        }
        for field in ["offset", "rotation", "scale"] {
            assert_eq!(turned["place"][field], shapes(&bench)[0][field], "{field}: {turned}");
        }
        assert!(!turned["other_places"].as_array().unwrap().contains(&turned["place"]), "{turned}");
        turned["place"].clone()
    };
    let others = added["other_places"].as_array().unwrap();
    for other in others.iter().chain([&added["place"]]) {
        assert_eq!(turn(json!({})), *other);
    }
    let about = |axis: &str| turn(json!({ "shape": 0, "about": axis }))["rotation"].clone();
    assert_eq!(about("z"), json!([0.0, 0.0, 270.0]), "KiCad counts clockwise");
    for _ in 1..4 {
        about("z");
    }
    assert_eq!([about("x"), added["place"]["rotation"].clone()], [json!([270.0, 0.0, 0.0]), json!([0.0, 0.0, 0.0])]);
}

#[test]
fn t_tools_123_the_last_shape_is_meant_when_none_is_named() {
    let bench = with_file(HostMode::App);
    for _ in 0..2 {
        add(&bench);
    }
    let first = shapes(&bench)[0].clone();
    let turned = bench.change("turn_shape", json!({ "footprint": RESISTOR, "about": "z" }));
    assert_eq!(turned["shape"], 1);
    let after = shapes(&bench);
    assert_eq!((&after[0], &after[1]["rotation"]), (&first, &turned["place"]["rotation"]));
}

#[test]
fn t_tools_123_what_cannot_be_turned_is_refused_and_named() {
    let bench = with_file(HostMode::App);
    let refused = bench.refused("turn_shape", json!({ "footprint": RESISTOR }));
    assert!(refused.code == "NOT_FOUND" && refused.message.contains("no 3D shape"), "{refused}");
    add(&bench);
    for (arguments, code, reason) in [
        (json!({ "footprint": RESISTOR, "shape": 1 }), "NOT_FOUND", "3D shape 1"),
        (json!({ "footprint": "Own:Nothing" }), "NOT_FOUND", "Own:Nothing"),
        (json!({ "footprint": RESISTOR, "about": "w" }), "INVALID_ARGS", "unknown variant `w`"),
        (json!({ "footprint": RESISTOR, "shape": -1 }), "INVALID_ARGS", "shape"),
        (json!({ "footprint": RESISTOR, "degrees": 90 }), "INVALID_ARGS", "unknown field `degrees`"),
    ] {
        let refused = bench.refused("turn_shape", arguments);
        assert!(refused.code == code && refused.message.contains(reason), "{refused}");
    }
}

#[test]
fn t_tools_86_shapes_are_placed_by_numbers_described_and_removed() {
    let bench = with_file(HostMode::App);
    for _ in 0..2 {
        add(&bench);
    }
    let mut expected = shapes(&bench);
    let edited = bench.change(
        "edit_electronic_part",
        correction(json!([
            { "type": "place_shape", "index": 1, "offset": [1, 2.5, 0], "rotation": [90, 0, 270] },
            { "type": "describe_shape", "index": 1, "license": "CC BY 4.0" },
        ])),
    );
    assert_eq!(edited["used_by"], json!({ "total": 2, "first": ["R1", "R2"] }));
    expected[1]["offset"] = json!([1.0, 2.5, 0.0]);
    expected[1]["rotation"] = json!([90.0, 0.0, 270.0]);
    expected[1]["origin"]["license"] = json!("CC BY 4.0");
    assert_eq!(shapes(&bench), expected, "what is left out stays as it was");

    let edits = json!([
        { "type": "remove_shape", "index": 0 },
        { "type": "place_shape", "index": 0, "scale": [2, 2, 2] },
    ]);
    bench.change("edit_electronic_part", correction(edits));
    expected[1]["scale"] = json!([2.0, 2.0, 2.0]);
    assert_eq!(shapes(&bench), json!([expected[1]]), "counted as the edit before has left them");

    let item = json!({ "kind": "footprint", "name": RESISTOR, "from": "project" });
    let shown = bench.call("get_library_item", item).unwrap()["shapes"].clone();
    expected[1].as_object_mut().unwrap().remove("copy");
    assert_eq!(shown, json!([expected[1]]));
}

#[test]
fn t_tools_86_what_cannot_be_is_refused_with_its_place() {
    let bench = with_file(HostMode::App);
    let shape = ComponentModel::new("Resistor_SMD.3dshapes/R_0603_1608Metric.step");
    let edits = vec![FootprintEdit::AddShape { shape }];
    let commands = vec![Command::EditFootprint { footprint: bench.snapshot().project.footprints[0].id, edits }];
    bench.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    add(&bench);
    for (edit, code, reason) in [
        (json!({ "type": "place_shape", "index": 2 }), "NOT_FOUND", "no 3D shape 2"),
        (json!({ "type": "remove_shape", "index": 2 }), "NOT_FOUND", "no 3D shape 2"),
        (json!({ "type": "describe_shape", "index": 2 }), "NOT_FOUND", "no 3D shape 2"),
        (json!({ "type": "describe_shape", "index": 0, "source": "KiCad" }), "INVALID_ARGS", "from a file"),
        (json!({ "type": "describe_shape", "index": 1, "source": "x".repeat(501) }), "INVALID_ARGS", "500 characters"),
        (json!({ "type": "place_shape", "index": 1, "scale": [1, 0, 1] }), "INVALID_ARGS", "scale"),
        // Only a file can bring a new shape, not the name that the project has for a copy.
        (
            json!({ "type": "add_shape", "shape": { "copy": "0123.step" } }),
            "INVALID_ARGS",
            "unknown variant `add_shape`",
        ),
    ] {
        let edits = json!([{ "type": "height", "height": 1 }, edit]);
        let refused = bench.refused("edit_electronic_part", correction(edits));
        assert!(refused.code == code && refused.message.contains(reason), "{refused}");
        assert!(refused.message.contains("edits[1]"), "{refused}");
    }
}
