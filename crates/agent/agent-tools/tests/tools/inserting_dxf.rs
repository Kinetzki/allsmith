//! A drawing of another program in a sketch, and how an agent reads a sketch with thousands of points.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::support::{Bench, part_ref};

/// A circle with a radius of 5 around (20, 10).
pub const CIRCLE: &str = "0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\n0\n10\n20\n20\n10\n40\n5\n0\nENDSEC\n0\nEOF\n";

/// What clients take in at once, with the fewest bytes that a token of such a reply has.
const MAX_BYTES: usize = 25_000 * 2;

/// Code and value of each tag, divided by `|`.
fn dxf(entities: &str) -> String {
    let tags = format!("0 SECTION|2 ENTITIES|{entities}|0 ENDSEC|0 EOF");
    let tags = tags.split('|').map(|tag| tag.split_once(' ').unwrap());
    tags.map(|(code, value)| format!("{code}\n{value}\n")).collect()
}

/// Lines that do not touch each other.
fn lines(count: usize) -> String {
    let line = |index: usize| format!("0 LINE|8 0|10 {index}|20 0|11 {index}|21 5");
    dxf(&(0..count).map(line).collect::<Vec<_>>().join("|"))
}

struct Drawn {
    bench: Bench,
    part: Value,
    sketch: Value,
}

impl Drawn {
    /// A part with an empty sketch, and a file in its project folder.
    fn beside(path: &str, contents: impl Into<Vec<u8>>) -> Self {
        let bench = Bench::new();
        bench.repository.add_external(path, contents);
        let part = bench.change("add_part", json!({ "name": "Plate" }))["part"].clone();
        let sketch = bench.change("add_sketch", json!({ "part": part, "plane": { "type": "xy" } }))["sketch"].clone();
        Self { bench, part, sketch }
    }

    fn wish(&self, mut tool: Value) -> Value {
        tool["type"] = json!("insert_dxf");
        json!({ "part": self.part, "sketch": self.sketch, "tool": tool })
    }

    fn insert(&self, tool: Value) -> Value {
        self.bench.change("use_sketch_tool", self.wish(tool))
    }

    /// All pages of the sketch, one after the other.
    fn read(&self) -> Vec<Value> {
        let (mut items, mut start) = (Vec::new(), Some(json!(0)));
        while let Some(from) = start {
            let item = part_ref(&self.part);
            let arguments = json!({ "item": item, "sketch": self.sketch, "start": from });
            let page = self.bench.call("get_model", arguments).unwrap();
            assert!(page.to_string().len() < MAX_BYTES, "{} bytes", page.to_string().len());
            items.extend(page["items"].as_array().unwrap().clone());
            assert_eq!((&page["revision"], &page["sketch"]), (&json!(self.bench.revision()), &self.sketch));
            start = page.get("next_start").cloned();
            assert!(start.is_some() || page["total"] == items.len(), "{} of {}", items.len(), page["total"]);
        }
        items
    }
}

#[test]
fn t_tools_115_a_dxf_file_goes_into_a_sketch_and_the_reply_tells_its_size() {
    let plate = "0 LINE|8 0|10 0|20 0|11 60|21 0|0 LINE|8 0|10 60|20 0|11 60|21 40.01|0 LINE|8 0|10 60|20 40|11 0|21 0|\
        0 TEXT|8 0|10 0|20 -9|40 5|1 Plate|0 DIMENSION|8 0";
    let drawn = Drawn::beside("in/plate.dxf", dxf(plate));
    let reply = drawn.insert(json!({ "path": "in/plate.dxf" }));
    assert_eq!((&reply["size"], &reply["corners"]), (&json!([60.0, 40.01]), &json!([[0.0, 0.0], [60.0, 40.01]])));
    assert_eq!(
        (&reply["unit"], &reply["file_names_unit"], &reply["closed_gaps"]),
        (&json!("mm"), &json!(false), &json!(1))
    );
    let left_out = json!([{ "kind": "text", "count": 1 }, { "kind": "dimension", "count": 1 }]);
    assert_eq!(reply["left_out"], left_out);
    assert_eq!((&reply["made"]["total"], reply.get("under_constrained")), (&json!(6), None), "{reply}");
    assert_eq!(drawn.read(), *reply["made"]["first"].as_array().unwrap());

    let kind = json!({ "type": "extrude", "sketch": drawn.sketch, "distance": 3 });
    let made = drawn.bench.change("add_feature", json!({ "part": drawn.part, "kind": kind }));
    assert_eq!(made["problems"], json!([]), "its outline is closed: {made}");
}

#[test]
fn t_tools_115_a_file_without_a_unit_is_tried_again_in_another_one() {
    let drawn = Drawn::beside("in/circle.dxf", CIRCLE);
    assert_eq!(drawn.insert(json!({ "path": "in/circle.dxf" }))["size"], json!([10.0, 10.0]));
    drawn.bench.change("undo", json!({}));
    let wanted = json!({ "path": "in/circle.dxf", "unit": "in", "center": [1, 2], "construction": true });
    let reply = drawn.insert(wanted);
    assert_eq!((&reply["size"], &reply["unit"]), (&json!([254.0, 254.0]), &json!("in")));
    let [center, circle] = &drawn.read()[..] else { panic!("{reply}") };
    assert_eq!(center["geometry"]["at"], json!([1.0, 2.0]));
    assert_eq!((&circle["geometry"]["radius"], &circle["construction"]), (&json!(127.0), &json!(true)));
}

#[test]
fn t_tools_115_a_file_from_outside_or_a_wrong_word_is_refused() {
    let drawn = Drawn::beside("../circle.dxf", CIRCLE);
    drawn.bench.repository.add_external("letter.dxf", "Dear all");
    let refused = |tool: Value| {
        let error = drawn.bench.refused("use_sketch_tool", drawn.wish(tool));
        (error.code, error.message)
    };
    assert_eq!(refused(json!({ "path": "../circle.dxf" })).0, "PATH_OUTSIDE_PROJECT");
    assert_eq!(refused(json!({ "path": "missing.dxf" })).0, "NOT_FOUND");
    let (code, message) = refused(json!({ "path": "letter.dxf" }));
    assert!(code == "IMPORT_FAILED" && message.contains("cannot be read as DXF"), "{code}: {message}");
    for (tool, words) in [
        (json!({ "path": "letter.dxf", "unit": "yards" }), ["unknown variant `yards`", "`ft`"]),
        (json!({ "path": "letter.dxf", "scale": 2 }), ["unknown field `scale`", "`unit`"]),
        (json!({}), ["missing field `path`", "tool"]),
    ] {
        let (code, message) = refused(tool);
        assert_eq!(code, "INVALID_ARGS", "{message}");
        assert!(words.iter().all(|word| message.contains(word)), "{message}");
    }
}

#[test]
fn t_tools_115_a_sketch_with_thousands_of_points_is_read_in_pages() {
    let drawn = Drawn::beside("comb.dxf", lines(900));
    let bytes = |reply: &Value| reply.to_string().len();
    let reply = drawn.insert(json!({ "path": "comb.dxf" }));
    assert!(bytes(&reply) < MAX_BYTES, "{} bytes", bytes(&reply));
    assert_eq!(reply["made"]["total"], 2_700);

    let drawing = drawn.sketch.clone();
    let shapes = json!([{ "type": "circle", "label": "bore", "center": [450, 50], "radius": 3 }]);
    let small = json!({ "part": drawn.part, "plane": { "type": "xy" }, "shapes": shapes });
    let small = drawn.bench.change("add_sketch", small)["sketch"].clone();
    let shown = drawn.bench.call("get_model", json!({ "item": part_ref(&drawn.part) })).unwrap();
    assert!(bytes(&shown) < MAX_BYTES, "{} bytes", bytes(&shown));
    let [long, short] = &shown["features"].as_array().unwrap()[..] else { panic!("{shown}") };
    assert_eq!((&long["id"], &long["shortened"]), (&drawing, &json!(true)));
    assert_eq!(long["kind"]["sketch"]["entities"], json!({ "total": 2_700 }));
    assert_eq!(long["status"], json!({ "type": "ok", "under_constrained": { "total": 1_800 } }));
    assert_eq!((&short["id"], short.get("shortened")), (&small, None));
    assert_eq!(short["kind"]["sketch"]["entities"].as_array().unwrap().len(), 2);

    let items = drawn.read();
    let ids: BTreeSet<_> = items.iter().map(|item| item["id"].as_str().unwrap()).collect();
    assert_eq!((items.len(), ids.len()), (2_700, 2_700), "each of them once");
    let line = items.iter().find(|item| item["geometry"]["type"] == "line").unwrap();
    let edits = json!([{ "type": "remove_entity", "entity": line["id"] }]);
    let edited = json!({ "part": drawn.part, "sketch": drawing, "edits": edits });
    let edited = drawn.bench.change("edit_sketch", edited);
    assert!(bytes(&edited) < MAX_BYTES, "{} bytes", bytes(&edited));
    assert!(edited["under_constrained"]["total"].as_u64().is_some(), "only the first ones are named");
}

#[test]
fn get_model_shows_one_sketch_with_its_constraints() {
    let bench = Bench::new();
    let plate = bench.add_box("Plate", [40.0, 30.0, 10.0]);
    let read = |sketch: &Value, start: Value| {
        bench.call("get_model", json!({ "item": part_ref(&plate.part), "sketch": sketch, "start": start }))
    };
    let shown = read(&plate.sketch, Value::Null).unwrap();
    assert_eq!((&shown["name"], &shown["plane"]), (&json!("Sketch 1"), &json!({ "type": "xy", "offset": 0.0 })));
    let items = shown["items"].as_array().unwrap();
    let is_constraint = |item: &&Value| item.get("rule").is_some();
    let (entities, constraints) =
        (items.iter().filter(|item| !is_constraint(item)), items.iter().filter(is_constraint));
    assert_eq!(entities.count(), 8);
    assert!(constraints.count() >= 4, "{shown}");
    assert_eq!(read(&plate.sketch, json!(8)).unwrap()["items"][0], items[8]);

    let refusal = |arguments: Value| bench.call("get_model", arguments).unwrap_err().code;
    assert_eq!(read(&plate.extrude, Value::Null).unwrap_err().code, "INVALID_ARGS");
    assert_eq!(read(&plate.part, Value::Null).unwrap_err().code, "NOT_FOUND");
    assert_eq!(refusal(json!({ "sketch": plate.sketch })), "INVALID_ARGS");
    assert_eq!(refusal(json!({ "item": part_ref(&plate.part), "start": 3 })), "INVALID_ARGS");
}
