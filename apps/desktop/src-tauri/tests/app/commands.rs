use allsmith_desktop_lib::exchange::export_as_user;
use allsmith_doc_model::{
    AssemblyId, Command, DisplayUnits, DrawingId, DrawingView, FeatureKind, InstanceId, JointId, ModelRef, Sheet,
    SketchGeometry, ViewDirection, ViewId, ViewKind,
};
use allsmith_session::{ErrorCode, ExportFormat, ExportTarget, testing::samples::box_part};
use serde_json::{Value, json};

use crate::support::{Rig, Window, on_disk};

#[test]
fn t_shell_01_commands_run_as_the_user_and_answer_with_the_outcome() {
    let rig = Rig::new();
    let before = rig.snapshot()["revision"].as_u64().unwrap();
    let outcome = rig.window.call("change_apply", rig.rename("Lid"));
    let part = json!({ "type": "part", "id": rig.sample.part });
    let expected = json!({ "revision": before + 1, "changed": [part], "failures": [], "skipped": [], "warnings": [] });
    assert_eq!(outcome, expected);
    let after = rig.snapshot();
    assert_eq!(after["project"]["parts"][0]["name"], "Lid");
    assert_eq!(after["undo"]["actor"], "user");
}

#[test]
fn t_shell_01_refusals_carry_their_code_and_change_nothing() {
    let rig = Rig::new();
    let before = rig.snapshot();
    let missing = json!({ "type": "part", "id": allsmith_doc_model::PartId::new() });
    let nobody = allsmith_doc_model::PartId::new();
    let delete = json!({ "type": "delete_part", "part": nobody });
    let cases = [
        ("change_apply", json!({ "commands": [delete], "label": null }), "NOT_FOUND"),
        ("change_redo", json!({}), "NOTHING_TO_REDO"),
        ("query_topology", json!({ "of": { "part": nobody } }), "NOT_FOUND"),
        ("query_bill_of_materials", json!({ "assembly": nobody }), "NOT_FOUND"),
        ("drawing_render", json!({ "drawing": nobody }), "NOT_FOUND"),
        ("scene_changes", json!({ "model": missing, "known": {}, "exploded": false }), "NOT_FOUND"),
        (
            "exchange_export",
            json!({ "target": { "type": "model", "id": missing }, "format": "step", "despiteProblems": false }),
            "NOT_FOUND",
        ),
        (
            "exchange_export_all",
            json!({ "items": [{ "type": "board", "id": nobody }], "format": "jlcpcb", "despiteProblems": false }),
            "NOT_FOUND",
        ),
        (
            "exchange_export_cutting",
            json!({ "shape": { "type": "sketch", "part": nobody, "sketch": nobody } }),
            "NOT_FOUND",
        ),
        ("exchange_export_printing", json!({ "parts": [nobody] }), "NOT_FOUND"),
        ("project_open_recent", json!({ "folder": "C:\\Windows", "discard": true }), "INVALID_ARGS"),
    ];
    for (command, arguments, code) in cases {
        let error = rig.window.refusal(command, arguments);
        assert_eq!(error["code"], code, "{command}: {error}");
        assert!(error["message"].as_str().is_some_and(|message| !message.is_empty()), "{command}: {error}");
    }
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn t_shell_01_a_change_made_from_an_older_state_is_refused() {
    let rig = Rig::new();
    let seen = rig.snapshot()["revision"].clone();
    let renaming_from = |name: &str, revision: &Value| {
        let mut arguments = rig.rename(name);
        arguments["baseRevision"] = revision.clone();
        arguments
    };
    let outcome = rig.window.call("change_apply", renaming_from("Lid", &seen));
    let after = rig.snapshot();
    let error = rig.window.refusal("change_apply", renaming_from("Cover", &seen));
    assert_eq!(error["code"], "STALE_REVISION", "{error}");
    assert_eq!(rig.snapshot(), after);
    rig.window.call("change_apply", renaming_from("Cover", &outcome["revision"]));
    assert_eq!(rig.snapshot()["project"]["parts"][0]["name"], "Cover");
}

#[test]
fn t_shell_01_malformed_arguments_never_reach_the_session() {
    let rig = Rig::new();
    let before = rig.snapshot();
    let cases = [
        ("change_apply", json!({ "commands": [{ "type": "erase_disk" }], "label": null })),
        ("change_apply", json!({ "commands": "rename", "label": null })),
        ("change_apply", json!({ "commands": [], "label": null, "baseRevision": "latest" })),
        ("query_topology", json!({ "of": { "part": "../../secret" } })),
        ("query_topology", json!({ "of": { "circuit": allsmith_doc_model::PartId::new() } })),
        ("project_recover", json!({})),
        ("project_recover", json!({ "answer": "keep" })),
        ("settings_set_theme", json!({ "theme": "<script>" })),
        ("no_such_command", json!({})),
    ];
    for (command, arguments) in cases {
        rig.window.refusal(command, arguments);
    }
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn t_shell_01_nothing_can_be_asked_while_no_project_is_open() {
    let rig = Rig::closed(false);
    assert_eq!(rig.window.call("project_current", json!({})), Value::Null);
    for command in ["query_snapshot", "change_undo", "change_redo", "change_cancel_transaction", "project_save"] {
        assert_eq!(rig.window.refusal(command, json!({}))["code"], "NOT_FOUND", "{command}");
    }
}

#[test]
fn t_seam_21_a_command_from_the_window_is_one_undo_step_of_the_user() {
    let rig = Rig::new();
    let before = rig.snapshot();
    let commands = json!([
        { "type": "rename_part", "part": rig.sample.part, "name": "Lid" },
        { "type": "set_units", "units": "inches" },
    ]);
    rig.window.call("change_apply", json!({ "commands": commands, "label": "Tidy up" }));
    let changed = rig.snapshot();
    assert_eq!(changed["undo"], json!({ "label": "Tidy up", "actor": "user" }));
    assert_eq!(rig.window.session().snapshot().project.units, DisplayUnits::Inches);
    rig.window.call("change_undo", json!({}));
    let undone = rig.snapshot();
    assert_eq!(undone["project"], before["project"]);
    assert_eq!(undone["redo"], json!({ "label": "Tidy up", "actor": "user" }));
    rig.window.call("change_redo", json!({}));
    assert_eq!(rig.snapshot()["project"], changed["project"]);
}

#[test]
fn t_seam_25_a_sketch_drag_previews_without_a_trace_and_commits_once() {
    let rig = Rig::new();
    let (part, sketch) = (rig.sample.part, rig.sample.sketch);
    let before = rig.snapshot();
    let point = corner(&rig, [0.0, 0.0]);
    let drag = |x: f64| {
        let edits = json!([{ "type": "move_point", "point": point, "to": [x, 0.0] }]);
        json!([{ "type": "edit_sketch", "part": part, "sketch": sketch, "edits": edits }])
    };
    for x in [-1.0, -2.5, -4.0] {
        let preview = rig.window.call("change_preview", json!({ "part": part, "commands": drag(x) }));
        assert_eq!(preview["sketch_points"][sketch.to_string()][&point], json!([x, 0.0]));
    }
    assert_eq!(rig.snapshot(), before, "a preview changes nothing");
    rig.window.call("change_apply", json!({ "commands": drag(-4.0), "label": null }));
    let after = rig.snapshot();
    assert_eq!(after["parts"][part.to_string()]["sketch_points"][sketch.to_string()][&point], json!([-4.0, 0.0]));
    assert_eq!(after["revision"].as_u64(), before["revision"].as_u64().map(|revision| revision + 1));
    rig.window.call("change_undo", json!({}));
    assert_eq!(rig.snapshot()["project"], before["project"]);
}

#[test]
fn t_seam_25_a_sketch_tool_previews_without_a_trace_and_is_one_undo_step() {
    let rig = Rig::new();
    let (part, sketch) = (rig.sample.part, rig.sample.sketch);
    let before = rig.snapshot();
    let round = |radius: f64| json!({ "type": "round_corner", "point": corner(&rig, [0.0, 0.0]), "radius": radius });
    let args = |tool: Value| json!({ "part": part, "sketch": sketch, "points": [], "tool": tool });
    let preview = rig.window.call("tool_preview_in_sketch", args(round(3.0)));
    assert_eq!(preview["replaced"].as_array().unwrap().len(), 2, "both sides of the corner get shorter");
    let refusal = rig.window.refusal("tool_preview_in_sketch", args(round(3000.0)));
    assert!(refusal["details"]["at_most"].as_f64().unwrap() > 3.0, "{refusal}");
    assert_eq!(rig.snapshot(), before, "a preview changes nothing");

    let used = rig.window.call("tool_use_in_sketch", args(round(3.0)));
    assert_eq!(used["outcome"]["revision"].as_u64(), before["revision"].as_u64().map(|revision| revision + 1));
    assert_eq!(rig.snapshot()["undo"], json!({ "label": "Round corner", "actor": "user" }));
    let center = json!({ "id": allsmith_doc_model::EntityId::new(), "construction": false, "geometry": { "type": "point", "at": [9.0, 9.0] } });
    let slot = json!({ "type": "slot", "from": center["id"], "to": [15.0, 9.0], "width": 4.0 });
    let with_point =
        json!({ "points": [{ "type": "add_entity", "entity": center }], "part": part, "sketch": sketch, "tool": slot });
    assert_eq!(rig.window.call("tool_use_in_sketch", with_point)["made"][0], center);
    rig.window.call("change_undo", json!({}));
    rig.window.call("change_undo", json!({}));
    assert_eq!(rig.snapshot()["project"], before["project"]);
}

#[test]
fn t_seam_25_edges_taken_into_a_sketch_are_one_undo_step() {
    let rig = Rig::new();
    let part = rig.sample.part;
    let sketch = allsmith_doc_model::FeatureId::new();
    let top = json!({ "kind": "face", "name": format!("{}/cap/end", rig.sample.extrude), "neighbors": [] });
    let drawn = json!({ "plane": { "type": "face", "face": &top }, "entities": [], "constraints": [] });
    let step = json!({ "id": sketch, "name": "Lid", "kind": { "type": "sketch", "sketch": drawn } });
    let add = json!([{ "type": "add_feature", "part": part, "feature": step, "after": null }]);
    rig.window.call("change_apply", json!({ "commands": add, "label": null }));
    let before = rig.snapshot();

    let args = |face: &Value| json!({ "part": part, "sketch": sketch, "shapes": [face], "construction": true });
    let mut lost = top.clone();
    lost["name"] = json!(format!("{}/cap/middle", rig.sample.extrude));
    let refusal = rig.window.refusal("tool_take_edges", args(&lost));
    assert_eq!((&refusal["code"], &refusal["details"]), (&json!("REF_LOST"), &json!({ "reference": lost })));
    assert_eq!(rig.snapshot(), before);

    let taken = rig.window.call("tool_take_edges", args(&top));
    let followed = taken["made"].as_array().unwrap().iter().filter(|entity| entity["follows"]["kind"] == "edge");
    assert_eq!(followed.filter(|entity| entity["construction"] == true).count(), 4, "{taken}");
    assert_eq!(taken["left_out"], json!([]));
    let after = rig.snapshot();
    assert_eq!(after["undo"], json!({ "label": "Take edges", "actor": "user" }));
    assert_eq!(after["parts"][part.to_string()]["strays"], json!({}));
    rig.window.call("change_undo", json!({}));
    assert_eq!(rig.snapshot()["project"], before["project"]);
}

#[test]
fn t_seam_26_a_standard_part_is_added_once_and_found_again() {
    let rig = Rig::new();
    let before = rig.snapshot();
    let screw = |length: Value| json!({ "kind": "cap_screw", "size": "M3", "length": length });
    let refusal = rig.window.refusal("tool_add_standard_part", screw(json!(0.0)));
    assert_eq!((&refusal["code"], &refusal["details"]["field"]), (&json!("INVALID_ARGS"), &json!("length")));
    assert_eq!(rig.snapshot(), before);

    let made = rig.window.call("tool_add_standard_part", screw(json!(10.0)));
    let after = rig.snapshot();
    let part = after["project"]["parts"].as_array().unwrap().last().unwrap();
    assert_eq!((&part["name"], &part["id"]), (&json!("Cap screw M3 × 10 (ISO 4762)"), &made["part"]));
    assert_eq!((&made["is_new"], &after["undo"]["label"]), (&json!(true), &json!("Add standard part")));

    let found = rig.window.call("tool_add_standard_part", screw(json!(10.0)));
    assert_eq!((&found["part"], &found["is_new"]), (&made["part"], &json!(false)));
    assert_eq!(rig.snapshot(), after);
    let nut = json!({ "kind": "nut", "size": "M3", "length": null });
    assert_eq!(rig.window.call("tool_add_standard_part", nut)["is_new"], true);
}

#[test]
fn t_seam_26_a_part_is_exchanged_and_repeated_in_one_step_each() {
    let rig = Rig::new();
    let twin = box_part("Twin", [30.0, 20.0, 10.0]);
    rig.window.call("change_apply", json!({ "commands": twin.commands, "label": null }));
    let assembly = AssemblyId::new();
    let [on, above, beside] = [InstanceId::new(), InstanceId::new(), InstanceId::new()];
    let put = |id: InstanceId, x: f64| {
        let placement = json!({ "translation": [x, 0, 0], "rotation": [0, 0, 0, 1] });
        let instance = json!({ "id": id, "part": rig.sample.part, "grounded": true, "placement": placement });
        json!({ "type": "add_instance", "assembly": assembly, "instance": instance })
    };
    let face = |instance: InstanceId, end: &str| {
        let shape = json!({ "kind": "face", "name": format!("{}/cap/{end}", rig.sample.extrude), "neighbors": [] });
        json!({ "instance": instance, "at": { "type": "shape", "shape": shape } })
    };
    let seat = json!({ "id": JointId::new(), "parent": face(on, "end"), "child": face(above, "start"), "flip": true, "motion": { "type": "rigid" } });
    let commands = json!([
        { "type": "add_assembly", "id": assembly, "name": "Tower" },
        put(on, 0.0), put(above, 100.0), put(beside, 200.0),
        { "type": "add_joint", "assembly": assembly, "joint": seat },
    ]);
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));
    let before = rig.snapshot();

    let into = |part: Value| json!({ "assembly": assembly, "instances": [above], "part": part });
    let refusal = rig.window.refusal("tool_exchange_part", into(json!(rig.sample.part)));
    assert_eq!((&refusal["code"], rig.snapshot() == before), (&json!("INVALID_ARGS"), true), "{refusal}");
    let exchanged = rig.window.call("tool_exchange_part", into(json!(twin.part)));
    assert_eq!((&exchanged["kept"], &exchanged["lost"]), (&json!([seat["id"]]), &json!([])));
    assert_eq!(rig.snapshot()["undo"], json!({ "label": "Exchange part", "actor": "user" }));

    let wish = json!({ "instance": above, "on_every_copy": true });
    let repeated = rig.window.call("tool_repeat_instance", json!({ "assembly": assembly, "repetition": wish }));
    let made = repeated["made"].as_array().unwrap();
    assert_eq!((made.len(), &repeated["taken"]), (1, &json!([])));
    let after = rig.snapshot();
    assert_eq!(after["undo"], json!({ "label": "Repeat instance", "actor": "user" }));
    let place = &after["assemblies"][assembly.to_string()]["placements"][made[0].as_str().unwrap()]["translation"];
    assert_eq!(place, &json!([200.0, 0.0, 10.0]), "on the other one, as high as the first");
    rig.window.call("change_undo", json!({}));
    rig.window.call("change_undo", json!({}));
    assert_eq!(rig.snapshot()["project"], before["project"]);
}

#[test]
fn t_seam_25_a_dragged_corner_takes_along_what_a_dimension_ties_to_it() {
    let rig = Rig::new();
    let (part, sketch) = (rig.sample.part, rig.sample.sketch);
    let (held, tied) = (corner(&rig, [0.0, 0.0]), corner(&rig, [30.0, 0.0]));
    let edit = |edits: Value| json!([{ "type": "edit_sketch", "part": part, "sketch": sketch, "edits": edits }]);
    let rule = json!({ "type": "horizontal_distance", "a": held, "b": tied, "value": 30.0 });
    let constraint = json!({ "id": allsmith_doc_model::ConstraintId::new(), "rule": rule });
    let add = edit(json!([{ "type": "add_constraint", "constraint": constraint }]));
    rig.window.call("change_apply", json!({ "commands": add, "label": null }));

    let drag = edit(json!([{ "type": "move_point", "point": held, "to": [-4.0, 0.0] }]));
    let preview = rig.window.call("change_preview", json!({ "part": part, "commands": drag }));
    rig.window.call("change_apply", json!({ "commands": drag, "label": null }));
    let after = &rig.snapshot()["parts"][part.to_string()];
    for (shown, name) in [(&preview, "preview"), (after, "commit")] {
        let points = &shown["sketch_points"][sketch.to_string()];
        for (point, x) in [(&held, -4.0), (&tied, 26.0)] {
            let at = points[point][0].as_f64().unwrap();
            assert!((at - x).abs() < 1e-6, "{name}: {at} instead of {x}");
        }
    }
}

fn corner(rig: &Rig, place: [f64; 2]) -> String {
    let snapshot = rig.window.session().snapshot();
    let feature = snapshot.project.part(rig.sample.part).unwrap().features.iter().find(|f| f.id == rig.sample.sketch);
    let FeatureKind::Sketch { sketch } = &feature.unwrap().kind else { panic!("not a sketch") };
    let is_there = |geometry: &SketchGeometry| matches!(geometry, SketchGeometry::Point { at } if *at == place);
    sketch.entities.iter().find(|entity| is_there(&entity.geometry)).unwrap().id.to_string()
}

#[test]
fn t_seam_26_a_submitted_form_rebuilds_the_part_and_updates_the_tree() {
    let rig = Rig::new();
    let (part, extrude) = (rig.sample.part, rig.sample.extrude);
    let mut kind = rig.snapshot()["project"]["parts"][0]["features"][1]["kind"].clone();
    assert_eq!(kind["distance"], 10.0);
    kind["distance"] = json!(25.0);
    let edit = json!({ "type": "edit_feature", "part": part, "feature": extrude, "kind": kind });
    let heard = rig.window.heard("session");
    rig.window.call("change_apply", json!({ "commands": [edit], "label": null }));
    let after = rig.snapshot();
    assert_eq!(after["project"]["parts"][0]["features"][1]["kind"]["distance"], 25.0);
    assert_eq!(after["parts"][part.to_string()]["features"][extrude.to_string()]["type"], "ok");
    let topology = rig.window.call("query_topology", json!({ "of": { "part": part } }));
    assert_eq!(topology["revision"], after["revision"]);
    assert_eq!(topology["topology"]["bodies"][0]["volume"], 30.0 * 20.0 * 25.0);
    assert_eq!(heard.lock().unwrap()[0]["changed"], json!([{ "type": "part", "id": part }]));
}

#[test]
fn t_seam_27_an_exported_drawing_is_written_where_the_user_picked() {
    let window = Window::new(|disk| (on_disk(), vec![disk.to_owned()]), false);
    window.open(window.disk.path());
    let sample = allsmith_session::testing::samples::box_part("Base", [30.0, 20.0, 10.0]);
    let (drawing, view) = (DrawingId::new(), ViewId::new());
    let kind = ViewKind::Base { model: ModelRef::Part(sample.part), direction: ViewDirection::Front, exploded: 0.0 };
    let mut commands = sample.commands;
    commands.push(Command::AddDrawing { id: drawing, name: "Sheet".to_owned(), sheet: Sheet::default() });
    commands
        .push(Command::AddView { drawing, view: DrawingView { id: view, ..DrawingView::new(kind, [100.0, 100.0]) } });
    window.call("change_apply", json!({ "commands": commands, "label": null }));
    let rendered = window.call("drawing_render", json!({ "drawing": drawing }));
    assert_eq!(rendered["revision"], window.session().snapshot().revision);
    assert_eq!(rendered["sheet"]["views"][0]["id"], json!(view));

    let elsewhere = tempfile::TempDir::new().unwrap();
    for (format, name, start) in [(ExportFormat::Pdf, "a.pdf", "%PDF-"), (ExportFormat::Dxf, "a.dxf", "0\r\nSECTION")] {
        let path = elsewhere.path().join(name);
        std::fs::write(&path, "the file the user agreed to replace").unwrap();
        let target = ExportTarget::Drawing(drawing);
        let written = export_as_user(&window.session(), target, format, path.clone(), false).unwrap();
        assert_eq!(written.path, path.display().to_string());
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(start.as_bytes()), "{name} starts with {:?}", &bytes[..8]);
    }
    let gone = export_as_user(
        &window.session(),
        ExportTarget::Drawing(DrawingId::new()),
        ExportFormat::Pdf,
        elsewhere.path().join("b.pdf"),
        false,
    );
    assert_eq!(gone.unwrap_err().code, ErrorCode::NotFound);
    assert!(!elsewhere.path().join("b.pdf").exists());
}
