//! Whole documents, project settings and the undo history.

use allsmith_session::HostMode;
use serde_json::{Value, json};

use crate::support::{Bench, part_ref};

#[test]
fn documents_are_added_renamed_and_deleted() {
    let bench = Bench::new();
    let part = bench.change("add_part", json!({ "name": "Lid" }))["part"].clone();
    let assembly = bench.change("add_assembly", json!({ "name": "Case" }))["assembly"].clone();
    let sheet = json!({ "width": 297, "height": 210, "scale": 0.5 });
    let drawing = bench.change("add_drawing", json!({ "name": "Sheet", "sheet": sheet }))["drawing"].clone();
    let overview = bench.call("get_model", json!({})).unwrap();
    assert_eq!(overview["revision"], bench.revision());
    assert_eq!(overview["parts"], json!([{ "id": part, "name": "Lid", "features": 0, "bodies": 0 }]));
    assert_eq!(overview["assemblies"], json!([{ "id": assembly, "name": "Case", "instances": 0, "joints": 0 }]));
    assert_eq!(overview["drawings"], json!([{ "id": drawing, "name": "Sheet", "views": 0, "dimensions": 0 }]));
    assert_eq!(bench.snapshot().project.drawings[0].sheet.width, 297.0);

    for (item, name) in [
        (json!({ "type": "project" }), "Box"),
        (json!({ "type": "part", "id": part }), "Lid 2"),
        (json!({ "type": "assembly", "id": assembly }), "Case 2"),
        (json!({ "type": "drawing", "id": drawing }), "Sheet 2"),
    ] {
        bench.change("rename_item", json!({ "item": item, "name": name }));
    }
    let project = &bench.snapshot().project;
    let names = [&project.name, &project.parts[0].name, &project.assemblies[0].name, &project.drawings[0].name];
    assert_eq!(names, ["Box", "Lid 2", "Case 2", "Sheet 2"]);

    for (kind, id) in [("part", &part), ("assembly", &assembly), ("drawing", &drawing)] {
        bench.change("delete_item", json!({ "item": { "type": kind, "id": id } }));
    }
    let project = &bench.snapshot().project;
    assert_eq!((project.parts.len(), project.assemblies.len(), project.drawings.len()), (0, 0, 0));
}

#[test]
fn a_feature_is_renamed() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [4.0, 2.0, 1.0]);
    let item = json!({ "type": "feature", "part": made.part, "id": made.extrude });
    bench.change("rename_item", json!({ "item": item, "name": "Base" }));
    let shown = bench.call("get_model", json!({ "item": part_ref(&made.part) })).unwrap();
    assert_eq!((&shown["features"][0]["name"], &shown["features"][1]["name"]), (&json!("Sketch 1"), &json!("Base")));
}

#[test]
fn project_info_tells_what_undo_would_take_back() {
    for (host, unsaved) in [(HostMode::App, true), (HostMode::Headless, false)] {
        let bench = Bench::hosted_by(host);
        bench.change("add_part", json!({ "name": "Lid" }));
        bench.change("set_units", json!({ "units": "inches" }));
        let info = bench.call("project_info", json!({})).unwrap();
        assert_eq!(
            info,
            json!({
                "name": "memory",
                "revision": bench.revision(),
                "display_units": "inches",
                "unsaved_changes": unsaved,
                "parts": 1,
                "assemblies": 0,
                "drawings": 0,
                "circuits": 0,
                "boards": 0,
                "next_undo": { "label": "Set units", "actor": "agent" },
                "next_redo": null,
            })
        );
    }
}

#[test]
fn undo_and_redo_need_the_current_revision() {
    let bench = Bench::new();
    let part = bench.change("add_part", json!({ "name": "Lid" }))["part"].clone();
    for tool in ["undo", "redo"] {
        assert_eq!(bench.call(tool, json!({})).unwrap_err().code, "INVALID_ARGS");
        assert_eq!(bench.call(tool, json!({ "base_revision": 1 })).unwrap_err().code, "STALE_REVISION");
    }
    let before = bench.revision();
    let undone = bench.change("undo", json!({}));
    assert_eq!((&undone["revision"], &undone["changed"]), (&json!(before + 1), &json!([part_ref(&part)])));
    assert_eq!(bench.snapshot().project.parts.len(), 0);
    assert_eq!(bench.refused("undo", json!({})).code, "NOTHING_TO_UNDO");
    let redone = bench.change("redo", json!({}));
    assert_eq!(redone["revision"], before + 2);
    assert_eq!(bench.snapshot().project.parts.len(), 1);
    assert_eq!(bench.refused("redo", json!({})).code, "NOTHING_TO_REDO");
}

#[test]
fn t_tools_81_an_agent_sees_and_chooses_which_parts_are_exported() {
    let bench = Bench::new();
    let [nose, plate] = ["Nose", "Plate"].map(|name| bench.add_box(name, [4.0, 2.0, 1.0]).part);
    let shown = |part: &Value| {
        let overview = bench.call("get_model", json!({})).unwrap();
        let listed = overview["parts"].as_array().unwrap().iter().find(|one| one["id"] == *part).cloned().unwrap();
        let alone = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
        assert_eq!(listed.get("left_out_of_export"), alone.get("left_out_of_export"));
        listed.get("left_out_of_export").cloned()
    };
    let items = |parts: &[&Value]| parts.iter().map(|part| part_ref(part)).collect::<Vec<_>>();
    assert_eq!([&nose, &plate].map(shown), [None, None]);

    let before = bench.revision();
    let choice = json!({ "items": items(&[&nose, &plate]), "chosen": false });
    assert_eq!(bench.change("choose_for_export", choice)["revision"], before + 1);
    assert_eq!([&nose, &plate].map(shown), [Some(json!(true)), Some(json!(true))]);
    bench.change("choose_for_export", json!({ "items": items(&[&nose]), "chosen": true }));
    assert_eq!([&nose, &plate].map(shown), [None, Some(json!(true))], "the others keep their choice");

    let state = bench.state();
    let stale = json!({ "base_revision": before, "items": items(&[&nose]), "chosen": false });
    assert_eq!(bench.call("choose_for_export", stale).unwrap_err().code, "STALE_REVISION");
    let nobody = json!("00000000-0000-0000-0000-000000000001");
    for (items, code) in [(items(&[]), "INVALID_ARGS"), (items(&[&nose, &nobody]), "NOT_FOUND")] {
        assert_eq!(bench.refused("choose_for_export", json!({ "items": items, "chosen": false })).code, code);
    }
    assert_eq!(bench.state(), state);
}

#[test]
fn t_tools_82_an_agent_sees_and_chooses_which_boards_are_exported() {
    let bench = Bench::new();
    let nose = bench.add_box("Nose", [4.0, 2.0, 1.0]).part;
    let [main, power] =
        ["Main", "Power"].map(|name| bench.change("add_board", json!({ "name": name }))["board"].clone());
    let shown = |board: &Value| {
        let overview = bench.call("get_model", json!({})).unwrap();
        let listed = overview["boards"].as_array().unwrap().iter().find(|one| one["id"] == *board).cloned().unwrap();
        let alone = bench.call("get_board", json!({ "board": board })).unwrap();
        assert_eq!(listed.get("left_out_of_export"), alone.get("left_out_of_export"));
        listed.get("left_out_of_export").cloned()
    };
    let board_ref = |board: &Value| json!({ "type": "board", "id": board });
    assert_eq!([&main, &power].map(shown), [None, None]);

    let items = json!([board_ref(&power), part_ref(&nose)]);
    bench.change("choose_for_export", json!({ "items": items, "chosen": false }));
    assert_eq!([&main, &power].map(shown), [None, Some(json!(true))]);
    let part = bench.call("get_model", json!({ "item": part_ref(&nose) })).unwrap();
    assert_eq!(part["left_out_of_export"], true, "both kinds in one call");
    bench.change("choose_for_export", json!({ "items": [board_ref(&power)], "chosen": true }));
    assert_eq!([&main, &power].map(shown), [None, None]);

    let state = bench.state();
    let stale = json!({ "base_revision": 1, "items": [board_ref(&main)], "chosen": false });
    assert_eq!(bench.call("choose_for_export", stale).unwrap_err().code, "STALE_REVISION");
    let nobody = json!("00000000-0000-0000-0000-000000000001");
    let refused = bench.refused("choose_for_export", json!({ "items": [board_ref(&nobody)], "chosen": false }));
    assert_eq!(refused.code, "NOT_FOUND");
    assert_eq!(bench.state(), state);
}
