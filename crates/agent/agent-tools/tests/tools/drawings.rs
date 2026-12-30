use allsmith_doc_model::{DrawingView, ViewKind, ViewLines};
use serde_json::{Value, json};

use crate::{
    rendering::base_and_lid,
    support::{Bench, part_ref},
};

pub fn sheet_with_one_view(bench: &Bench) -> (Value, Value, Value) {
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let drawing = bench.change("add_drawing", json!({ "name": "Sheet" }))["drawing"].clone();
    let bottom = bench.shapes(&made.part, json!({ "kind": "edge", "near": [20, 0, 0], "limit": 1 }));
    let edits = json!([
        {
            "type": "add_view",
            "view": {
                "id": "front",
                "name": "Front",
                "position": [100, 100],
                "kind": { "type": "base", "model": part_ref(&made.part), "direction": "front" },
            },
        },
        {
            "type": "add_view",
            "view": { "position": [100, 200], "kind": { "type": "projected", "parent": "front", "side": "above" } },
        },
        {
            "type": "add_dimension",
            "dimension": {
                "id": "width",
                "view": "front",
                "kind": { "type": "linear", "a": { "shape": bottom[0]["reference"] } },
                "text_at": [0, -20],
            },
        },
        { "type": "set_title_block", "title_block": { "title": "Plate", "number": "1" } },
    ]);
    let edited = bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    (made.part, drawing, edited["ids"].clone())
}

#[test]
fn t_tools_07_views_and_dimensions_are_drawn_and_measured() {
    let bench = Bench::new();
    let (_, drawing, ids) = sheet_with_one_view(&bench);
    let labels: Vec<_> = ids.as_object().unwrap().keys().cloned().collect();
    assert_eq!(labels, ["front", "width"]);

    let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    assert_eq!((&shown["revision"], &shown["title_block"]["title"]), (&json!(bench.revision()), &json!("Plate")));
    let views = shown["views"].as_array().unwrap();
    assert_eq!(views.len(), 2);
    assert_eq!((&views[0]["id"], &views[0]["outcome"]["type"]), (&ids["front"], &json!("drawn")), "{shown}");
    let dimension = &views[0]["outcome"]["dimensions"][0];
    assert_eq!(dimension["id"], ids["width"]);
    assert_eq!((&dimension["outcome"]["value"], &dimension["outcome"]["text"]), (&json!(40.0), &json!("40")));
    assert!(!shown.to_string().contains("visible"), "drawn lines are left out: {shown}");
}

#[test]
fn t_tools_07_projected_views_move_along_with_their_parent() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let cut = json!({ "type": "section", "parent": ids["front"], "origin": [20, 0, 0], "normal": [1, 0, 0] });
    let section = json!({ "name": "Section A-A", "position": [250, 100], "kind": cut });
    let kind = json!({ "type": "base", "model": part_ref(&part), "direction": "front" });
    let moved = json!({ "id": ids["front"], "name": "Front", "position": [120, 90], "kind": kind });
    let edits = json!([{ "type": "add_view", "view": section }, { "type": "edit_view", "view": moved }]);
    bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));

    let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    let views = shown["views"].as_array().unwrap();
    let positions: Vec<_> = views.iter().map(|view| view["position"].clone()).collect();
    assert_eq!(positions, [json!([120.0, 90.0]), json!([120.0, 190.0]), json!([250.0, 100.0])]);
    assert!(!shown.to_string().contains("cutting_lines"), "drawn lines are left out: {shown}");
}

#[test]
fn t_tools_07_a_view_of_a_deleted_part_says_so() {
    let bench = Bench::new();
    let (part, drawing, _) = sheet_with_one_view(&bench);
    bench.change("delete_item", json!({ "item": part_ref(&part) }));
    let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    assert_eq!(shown["views"][0]["outcome"]["type"], "failed", "{shown}");
}

#[test]
fn t_tools_07_a_dimension_that_lost_its_edge_says_so() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let block = json!([{ "type": "rectangle", "label": "block", "min": [60, 0], "max": [75, 20] }]);
    let sketch = json!({ "part": part, "plane": { "type": "xy" }, "shapes": block });
    let sketch = bench.change("add_sketch", sketch)["sketch"].clone();
    let kind = json!({ "type": "extrude", "sketch": sketch, "distance": 10, "operation": { "type": "new_body" } });
    let extrude = bench.change("add_feature", json!({ "part": part, "kind": kind }))["feature"].clone();
    let edge = bench.shapes(&part, json!({ "kind": "edge", "near": [67.5, 0, 0], "limit": 1 }))[0]["reference"].clone();
    let kind = json!({ "type": "linear", "a": { "shape": edge } });
    let dimension = json!({ "view": ids["front"], "kind": kind, "text_at": [30, -20] });
    let edits = json!([{ "type": "add_dimension", "dimension": dimension }]);
    bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    let outcomes = || {
        let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
        [0, 1].map(|index| shown["views"][0]["outcome"]["dimensions"][index]["outcome"].clone())
    };
    assert_eq!(outcomes().map(|outcome| outcome["text"].clone()), ["40", "15"]);

    bench.change("delete_feature", json!({ "part": part, "feature": extrude }));
    let [kept, lost] = outcomes();
    assert_eq!(kept["text"], "40");
    assert_eq!(lost["type"], "dangling");
    assert!(lost["reason"].as_str().is_some_and(|reason| !reason.is_empty()), "{lost}");
    assert_eq!((lost.get("value"), lost.get("text")), (None, None), "the old number is gone");
}

#[test]
fn t_tools_07_a_dimension_that_its_view_cannot_show_moves_to_another_view() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let edit = |edit: Value| bench.change("edit_drawing", json!({ "drawing": drawing, "edits": [edit] }));
    let views = || bench.call("get_drawing", json!({ "drawing": drawing })).unwrap()["views"].clone();
    let depth = bench.shapes(&part, json!({ "kind": "edge", "near": [0, 10, 0], "limit": 1 }))[0]["reference"].clone();
    let mut dimension = json!({
        "id": "depth",
        "view": ids["front"],
        "kind": { "type": "linear", "a": { "shape": depth } },
        "text_at": [-30, 0],
    });
    let added = edit(json!({ "type": "add_dimension", "dimension": dimension }));
    let before = views();
    let hidden = &before[0]["outcome"]["dimensions"][1]["outcome"];
    assert_eq!(hidden["type"], "dangling", "the edge runs straight into the front view: {hidden}");
    assert!(hidden["reason"].as_str().is_some_and(|reason| !reason.is_empty()), "{hidden}");

    dimension["id"] = added["ids"]["depth"].clone();
    dimension["view"] = before[1]["id"].clone();
    edit(json!({ "type": "edit_dimension", "dimension": dimension }));
    let after = views();
    assert_eq!(after[0]["outcome"]["dimensions"].as_array().unwrap().len(), 1, "nothing stays behind");
    assert_eq!(after[1]["outcome"]["dimensions"][0]["outcome"]["text"], "20");
}

#[test]
fn t_tools_39_a_view_shows_an_assembly_as_far_apart_as_asked() {
    let bench = Bench::new();
    let (assembly, part) = (base_and_lid(&bench), part_ref(&bench.add_box("Plate", [40.0, 20.0, 10.0]).part));
    let drawing = bench.change("add_drawing", json!({ "name": "Sheet" }))["drawing"].clone();
    let view = |id: &Value, model: &Value, exploded: f64| {
        let kind = json!({ "type": "base", "model": model, "direction": "front", "exploded": exploded });
        json!({ "id": id, "position": [100, 100], "kind": kind })
    };
    let edit = |edit: &str, view: Value| json!({ "drawing": drawing, "edits": [{ "type": edit, "view": view }] });
    let shares = || {
        let views = bench.snapshot().project.drawings[0].views.clone();
        let share = |view: &DrawingView| match view.kind {
            ViewKind::Base { exploded, .. } => exploded,
            _ => panic!("{view:?}"),
        };
        views.iter().map(share).collect::<Vec<_>>()
    };
    let (before, old) = (bench.state()["project"].clone(), bench.revision());
    let added = bench.change("edit_drawing", edit("add_view", view(&json!("apart"), &assembly, 0.5)));
    assert_eq!(shares(), [0.5]);
    let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    assert_eq!(shown["views"][0]["outcome"]["type"], "drawn", "{shown}");
    assert!(!shown.to_string().contains("placements"), "where each part is drawn is left out: {shown}");
    let id = &added["ids"]["apart"];
    bench.change("edit_drawing", edit("edit_view", view(id, &assembly, 1.0)));
    assert_eq!(shares(), [1.0]);

    let mut late = edit("edit_view", view(id, &assembly, 0.2));
    late["base_revision"] = json!(old);
    assert_eq!(bench.call("edit_drawing", late).unwrap_err().code, "STALE_REVISION");
    for (model, exploded) in [(&assembly, 1.5), (&part, 0.5)] {
        let refused = bench.refused("edit_drawing", edit("edit_view", view(id, model, exploded)));
        let is_named = refused.message.contains("view.kind.exploded");
        assert_eq!((&*refused.code, is_named), ("INVALID_ARGS", true), "{exploded}: {refused}");
    }

    bench.change("undo", json!({}));
    assert_eq!(shares(), [0.5]);
    bench.change("undo", json!({}));
    assert_eq!(bench.state()["project"], before);
}

#[test]
fn t_tools_113_a_dimension_gets_a_tolerance_or_becomes_a_callout() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let edge = bench.shapes(&part, json!({ "kind": "edge", "near": [20, 0, 0], "limit": 1 }))[0]["reference"].clone();
    let length = json!({ "type": "linear", "a": { "shape": edge } });
    let with = |kind: &Value, tolerance: Value| {
        let (id, view) = (&ids["width"], &ids["front"]);
        let dimension = json!({ "id": id, "view": view, "kind": kind, "text_at": [0, -20], "tolerance": tolerance });
        json!({ "drawing": drawing, "edits": [{ "type": "edit_dimension", "dimension": dimension }] })
    };
    let shown = || bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    let outcome = || shown()["views"][0]["outcome"]["dimensions"][0]["outcome"].clone();
    for (tolerance, text) in [
        (json!({ "type": "both", "value": 0.1 }), "40 ±0.1"),
        (json!({ "type": "limits", "upper": 0.2, "lower": -0.1 }), "40 +0.2/−0.1"),
        (json!({ "type": "fit", "code": "h6" }), "40 h6 (0/−0.016)"),
        (json!(null), "40"),
    ] {
        bench.change("edit_drawing", with(&length, tolerance));
        assert_eq!((&outcome()["value"], &outcome()["text"]), (&json!(40.0), &json!(text)));
    }
    assert!(!shown().to_string().contains("rows"), "how the text is laid out is left out: {}", shown());

    let callout = json!({ "type": "hole", "edge": { "shape": edge } });
    bench.change("edit_drawing", with(&callout, json!(null)));
    let lost = json!({ "type": "dangling", "reason": "a hole callout needs the round edge or the wall of a hole" });
    assert_eq!(outcome(), lost, "a straight edge has nothing to say about a hole");

    let unknown = bench.refused("edit_drawing", with(&length, json!({ "type": "fit", "code": "H9" })));
    assert_eq!(unknown.code, "INVALID_ARGS");
    for code in ["H7", "H8", "f7", "g6", "h6", "k6", "n6", "p6", "s6"] {
        assert!(unknown.message.contains(code), "{code} is on offer: {unknown}");
    }
    let turned = with(&length, json!({ "type": "limits", "upper": -0.1, "lower": 0.2 }));
    assert_eq!(bench.refused("edit_drawing", turned).code, "INVALID_ARGS");
}

#[test]
fn t_tools_113_a_view_shows_the_lines_that_are_asked_for() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let kind = json!({ "type": "base", "model": part_ref(&part), "direction": "isometric" });
    for (lines, expected) in [
        (json!({ "hidden": false }), ViewLines { hidden: false, smooth: false }),
        (json!({ "smooth": true }), ViewLines { hidden: true, smooth: true }),
        (json!({}), ViewLines::USUAL),
    ] {
        let view = json!({ "id": ids["front"], "position": [100, 100], "kind": kind, "lines": lines });
        let edits = json!([{ "type": "edit_view", "view": view }]);
        bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
        assert_eq!(bench.snapshot().project.drawings[0].views[0].lines, expected);
    }
    let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap().to_string();
    assert!(!shown.contains("smooth"), "drawn lines are left out: {shown}");
}

#[test]
fn t_tools_114_notes_and_marks_are_added_changed_and_deleted() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let edge = bench.shapes(&part, json!({ "kind": "edge", "near": [20, 0, 10], "limit": 1 }))[0]["reference"].clone();
    let edit = |edits: Value| json!({ "drawing": drawing, "edits": edits });
    let words = json!({ "type": "text", "text": "Deburr all edges\nBag and label" });
    let mark = json!({ "type": "surface", "removal": "required", "ra": 1.6 });
    let on = json!({ "shape": edge });
    let added = bench.change(
        "edit_drawing",
        edit(json!([
            { "type": "add_note", "note": { "id": "remark", "at": [30, 60], "kind": words } },
            { "type": "add_note", "note": { "id": "mark", "view": ids["front"], "on": on, "at": [30, 25], "kind": mark } },
        ])),
    );
    let ids_of_notes = &added["ids"];
    let shown = || bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    let (sheet, view) = (shown()["notes"].clone(), shown()["views"][0]["outcome"]["notes"].clone());
    let remark = json!([{
        "id": ids_of_notes["remark"], "at": [30.0, 60.0], "text": "Deburr all edges Bag and label", "problem": null
    }]);
    let marked = json!([{ "id": ids_of_notes["mark"], "at": [130.0, 125.0], "text": "Ra 1.6", "problem": null }]);
    assert_eq!((sheet, view), (remark, marked), "how they are drawn is left out");

    let rougher = json!({ "type": "surface", "ra": 6.3 });
    let changed = json!({ "id": ids_of_notes["mark"], "at": [40, 70], "kind": rougher });
    bench.change(
        "edit_drawing",
        edit(json!([
            { "type": "edit_note", "note": changed },
            { "type": "delete_note", "note": ids_of_notes["remark"] },
        ])),
    );
    let after = shown();
    assert_eq!(after["views"][0]["outcome"]["notes"], json!([]), "without a view it stands on the sheet");
    assert_eq!(after["notes"].as_array().unwrap().len(), 1);
    assert_eq!((&after["notes"][0]["text"], &after["notes"][0]["at"]), (&json!("Ra 6.3"), &json!([40.0, 70.0])));
}

#[test]
fn t_tools_114_a_note_that_makes_no_sense_is_refused_with_its_field() {
    let bench = Bench::new();
    let (_, drawing, ids) = sheet_with_one_view(&bench);
    let add = |note: Value| json!({ "drawing": drawing, "edits": [{ "type": "add_note", "note": note }] });
    let text = |text: &str| json!({ "type": "text", "text": text });
    let on = json!({ "shape": { "kind": "edge", "name": "nothing", "neighbors": [] } });
    for (note, words) in [
        (json!({ "at": [0, 0], "kind": text(&"x".repeat(501)) }), "note.kind.text"),
        (json!({ "at": [0, 0], "kind": text(&"x\n".repeat(11)) }), "note.kind.text"),
        (json!({ "at": [0, 0], "kind": { "type": "surface", "ra": 0 } }), "note.kind.ra"),
        (json!({ "at": [0, 0], "on": on, "kind": text("Glue here") }), "note.view"),
        (json!({ "at": [0, 0], "kind": { "type": "surface", "removal": "maybe", "ra": 1 } }), "`not_allowed`"),
    ] {
        let refused = bench.refused("edit_drawing", add(note));
        assert_eq!((&*refused.code, refused.message.contains(words)), ("INVALID_ARGS", true), "{words}: {refused}");
    }
    let mut late = add(json!({ "view": ids["front"], "at": [0, 0], "kind": text("Glue here") }));
    late["base_revision"] = json!(bench.revision() - 1);
    assert_eq!(bench.call("edit_drawing", late).unwrap_err().code, "STALE_REVISION");
}

#[test]
fn t_tools_114_parts_have_the_numbers_of_the_bill_of_materials() {
    let bench = Bench::new();
    let assembly = base_and_lid(&bench);
    let drawing = bench.change("add_drawing", json!({ "name": "Sheet" }))["drawing"].clone();
    let kind = json!({ "type": "base", "model": assembly, "direction": "front", "exploded": 1 });
    let view =
        |id: &Value, numbers: Value| json!({ "id": id, "position": [210, 160], "kind": kind, "part_numbers": numbers });
    let edits = json!([
        { "type": "add_view", "view": view(&json!("front"), json!({})) },
        { "type": "set_parts_list", "shown": true },
    ]);
    let added = bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    let bill = bench.call("get_bom", json!({ "assembly": assembly["id"] })).unwrap();
    let expected = [(json!(1), json!("Base")), (json!(2), json!("Lid"))];
    let rows = bill["rows"].as_array().unwrap().iter().map(|row| (row["number"].clone(), row["name"].clone()));
    assert_eq!(rows.collect::<Vec<_>>(), expected);

    let shown = || bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    let numbers = |shown: &Value| shown["views"][0]["outcome"]["part_numbers"].clone();
    let before = shown();
    assert_eq!(before["parts_list"], json!({ "left_out": [], "problem": null }));
    let of_the_view = numbers(&before);
    assert_eq!((&of_the_view["left_out"], &of_the_view["problem"]), (&json!([]), &json!(null)));
    let circles = of_the_view["numbers"].as_array().unwrap();
    let named = circles.iter().map(|circle| (circle["number"].clone(), circle["name"].clone()));
    assert_eq!(named.collect::<Vec<_>>(), expected);
    let mut fields: Vec<_> = circles[0].as_object().unwrap().keys().cloned().collect();
    fields.sort();
    assert_eq!(fields, ["at", "instance", "name", "number"]);

    let lid = circles[1]["instance"].as_str().unwrap();
    let edits = json!([{ "type": "edit_view", "view": view(&added["ids"]["front"], json!({ lid: [60, 40] })) }]);
    bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    assert_eq!(numbers(&shown())["numbers"][1]["at"], json!([270.0, 200.0]), "it stands where the agent put it");

    let written = |name: &str| {
        let item = json!({ "type": "drawing", "id": drawing });
        bench.call("export_file", json!({ "item": item, "format": "dxf", "path": name })).unwrap();
        String::from_utf8(bench.repository.export(name).unwrap()).unwrap()
    };
    let has_list = |file: &str| file.contains("\r\nQty\r\n") && file.contains("\r\nLid\r\n");
    assert!(has_list(&written("out/listed.dxf")));
    let off = json!([
        { "type": "set_parts_list", "shown": false },
        { "type": "edit_view", "view": { "id": added["ids"]["front"], "position": [210, 160], "kind": kind } },
    ]);
    bench.change("edit_drawing", json!({ "drawing": drawing, "edits": off }));
    let after = shown();
    assert_eq!((&after["parts_list"], &numbers(&after)), (&json!(null), &json!(null)));
    assert!(!has_list(&written("out/plain.dxf")));
}

#[test]
fn t_tools_114_numbers_belong_to_assemblies() {
    let bench = Bench::new();
    let (part, drawing, ids) = sheet_with_one_view(&bench);
    let kind = json!({ "type": "base", "model": part_ref(&part), "direction": "front" });
    let view = json!({ "id": ids["front"], "position": [100, 100], "kind": kind, "part_numbers": {} });
    let edits = json!([{ "type": "edit_view", "view": view }]);
    let refused = bench.refused("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    let is_named = refused.message.contains("view.part_numbers");
    assert_eq!((&*refused.code, is_named), ("INVALID_ARGS", true), "{refused}");

    let edits = json!([{ "type": "set_parts_list", "shown": true }]);
    bench.change("edit_drawing", json!({ "drawing": drawing, "edits": edits }));
    let shown = bench.call("get_drawing", json!({ "drawing": drawing })).unwrap();
    assert_eq!(shown["parts_list"]["problem"], "no view shows an assembly", "it can be chosen before there is one");
}

#[test]
fn t_tools_07_drawings_are_exported() {
    let bench = Bench::new();
    let (part, drawing, _) = sheet_with_one_view(&bench);
    let item = json!({ "type": "drawing", "id": drawing });
    let export =
        |format: &str, path: &str| bench.call("export_file", json!({ "item": item, "format": format, "path": path }));
    assert_eq!(export("pdf", "out/plate.pdf").unwrap()["path"], "out/plate.pdf");
    assert!(bench.repository.export("out/plate.pdf").unwrap().starts_with(b"%PDF-"));
    export("dxf", "out/plate.dxf").unwrap();
    let dxf = String::from_utf8(bench.repository.export("out/plate.dxf").unwrap()).unwrap();
    assert!(dxf.trim_start().starts_with('0') && dxf.trim_end().ends_with("EOF"));
    assert_eq!(export("step", "out/plate.step").unwrap_err().code, "INVALID_ARGS");
    let model = json!({ "item": part_ref(&part), "format": "pdf", "path": "out/part.pdf" });
    assert_eq!(bench.call("export_file", model).unwrap_err().code, "INVALID_ARGS");
}
