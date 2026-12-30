//! 3D shapes that an agent puts on footprints.

use allsmith_session::HostMode;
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

fn shapes(bench: &Bench) -> Value {
    json!(bench.snapshot().project.footprints[0].models)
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
        assert_eq!(added["used_by"], json!({ "total": 2, "first": ["R1", "R2"] }));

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
        (without("path"), "missing field `path`"),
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
