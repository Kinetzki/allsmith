//! Components without a 3D shape of their own, and the shapes of similar ones.

use allsmith_electronics_model::{ComponentModel, LibraryRef, ShapeOrigin};
use allsmith_session::{HostMode, SimilarPart};
use serde_json::{Value, json};

use crate::{
    electronics::{place, two_resistors},
    support::Bench,
};

const RESISTOR: &str = "Resistor_SMD:R_0603_1608Metric";

fn similar(name: &str, has_same_body: bool) -> SimilarPart {
    let origin = Some(ShapeOrigin::Similar { instead_of: String::new() });
    let shape = ComponentModel { origin, ..ComponentModel::new(format!("Resistor_SMD.3dshapes/{name}.step")) };
    SimilarPart { name: LibraryRef::new("Resistor_SMD", name), shape, has_same_body, is_same_kind: true }
}

/// Two resistors, one of them on a board, and four similar footprints. Returns the board as well.
fn with_similar_ones() -> (Bench, Value) {
    let bench = Bench::hosted_by(HostMode::App);
    let board = two_resistors(&bench).board;
    bench.change("edit_board", json!({ "board": board, "edits": [place("R1", [10.0, 15.0])] }));
    let similar: Vec<_> = ["A", "B", "C", "D"].map(|name| similar(name, name == "A")).into();
    for part in &similar {
        bench.library.add_shape(&part.shape.file, part.shape.file.as_bytes());
    }
    let name = &bench.snapshot().project.footprints[0].name;
    bench.library.add_similar(name, similar);
    (bench, json!(board))
}

#[test]
fn t_tools_87_what_is_missing_on_a_board_is_listed_with_similar_shapes() {
    let (bench, board) = with_similar_ones();
    let before = bench.state();
    let found = bench.call("find_shapes", json!({ "board": board })).unwrap();
    assert_eq!((&found["total"], &found["revision"]), (&json!(1), &json!(bench.revision())), "{found}");
    let missing = &found["first"][0];
    assert_eq!((&missing["footprint"], &missing["components"]), (&json!(RESISTOR), &json!(["R1"])), "{found}");
    assert!(missing["reason"].as_str().unwrap().contains("3D shape"), "{found}");
    assert_eq!((&missing["stands_in"], &missing["more_similar"]), (&Value::Null, &json!(1)));
    let names = ["A", "B", "C"].map(|name| format!("Resistor_SMD:{name}"));
    let similar = missing["similar"].as_array().unwrap();
    assert_eq!(similar.iter().map(|part| part["name"].as_str().unwrap()).collect::<Vec<_>>(), names);
    assert_eq!(similar[0], json!({ "name": names[0], "same_body": true, "same_kind": true }));

    let one = bench.call("find_shapes", json!({ "footprint": RESISTOR })).unwrap();
    let similar = one["similar"].as_array().unwrap();
    assert_eq!(similar.len(), 4, "{one}");
    assert!(similar.iter().all(|part| part["height"].as_f64().unwrap() > 0.0), "{one}");
    assert_eq!(bench.state(), before);
}

#[test]
fn t_tools_87_a_similar_shape_stands_in() {
    let (bench, board) = with_similar_ones();
    let revision = bench.revision();
    let added = bench.change("add_shape", json!({ "footprint": RESISTOR, "similar": "Resistor_SMD:B" }));
    assert_eq!(added["revision"], json!(revision + 1));
    assert_eq!(added["used_by"], json!({ "total": 2, "first": ["R1", "R2"] }));
    let file = "Resistor_SMD.3dshapes/B.step";
    let shapes = json!(bench.snapshot().project.footprints[0].models);
    let last = shapes.as_array().unwrap().last().unwrap();
    assert_eq!((&last["file"], &last["origin"]["type"]), (&json!(file), &json!("similar")));
    let found = bench.call("find_shapes", json!({ "board": board })).unwrap();
    assert_eq!(found["first"][0]["stands_in"], json!(file), "{found}");
}

#[test]
fn t_tools_87_either_one_or_the_other_is_named() {
    let (bench, board) = with_similar_ones();
    let before = bench.state();
    for (tool, arguments, expected) in [
        ("find_shapes", json!({}), "give either `board` or `footprint`"),
        ("find_shapes", json!({ "board": board, "footprint": RESISTOR }), "give either `board` or `footprint`"),
        ("add_shape", json!({ "footprint": RESISTOR }), "give either `path` or `similar`"),
        (
            "add_shape",
            json!({ "footprint": RESISTOR, "path": "a.step", "similar": "Resistor_SMD:A" }),
            "give either `path` or `similar`",
        ),
    ] {
        let mut arguments = arguments;
        if tool == "add_shape" {
            arguments["base_revision"] = json!(bench.revision());
        }
        let refused = bench.call(tool, arguments).unwrap_err();
        assert_eq!((refused.code.as_str(), refused.message.as_str()), ("INVALID_ARGS", expected));
    }
    let nobody = json!({ "footprint": RESISTOR, "similar": "Resistor_SMD:Nobody" });
    assert_eq!(bench.refused("add_shape", nobody).code, "NOT_FOUND");
    assert_eq!(bench.state(), before);
}
