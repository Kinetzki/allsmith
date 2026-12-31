use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher};
use allsmith_doc_model::{Command, PartId};
use allsmith_session::{Actor, ChangeRequest, SessionEvent};
use serde_json::json;

use crate::support::Bench;

const TWO_BOXES: &str = "
    const { part } = design.add_part({ name: 'Boxes' });
    for (const [x, height] of [[0, 5], [100, 8]]) {
        const shape = { type: 'rectangle', label: 'r', min: [x, 0], max: [x + 10, 10] };
        const { sketch } = design.add_sketch({ part, plane: { type: 'xy' }, shapes: [shape] });
        const made = design.add_feature({ part, kind: { type: 'extrude', sketch, distance: height } });
        console.log(made.bodies.length);
    }
    return design.get_topology({ part, kind: 'face', direction: [0, 0, 1] }).shapes.map(face => face.origin[2]);
";

#[test]
fn t_script_01_t_seam_16_all_changes_are_one_undo_step() {
    let bench = Bench::new();
    let before = bench.revision();
    let ran = bench.change("run_script", json!({ "code": TWO_BOXES }));
    let expected = (&json!(before + 1), &json!([5, 8]), &json!(["1", "1"]));
    assert_eq!((&ran["revision"], &ran["result"], &ran["logs"]), expected);
    assert_eq!(ran["problems"], json!([]));
    let undo = bench.snapshot().undo.clone().unwrap();
    assert_eq!((undo.actor, undo.label.as_str()), (Actor::Agent, "Agent script"));
    assert_eq!(bench.snapshot().project.parts[0].features.len(), 4);

    bench.change("undo", json!({}));
    assert_eq!(bench.snapshot().project.parts.len(), 0);
    bench.change("redo", json!({}));
    assert_eq!(bench.snapshot().project.parts[0].features.len(), 4);
}

#[test]
fn a_script_that_only_reads_changes_nothing() {
    let bench = Bench::new();
    let before = json!(bench.revision());
    let ran = bench.change("run_script", json!({ "code": "return design.get_model().revision" }));
    assert_eq!((&ran["revision"], &ran["result"], &ran["changed"]), (&before, &before, &json!([])));
    assert!(bench.snapshot().undo.is_none());
}

#[test]
fn t_script_02_a_failing_script_changes_nothing() {
    let bench = Bench::new();
    let begin = "design.add_part({ name: 'a' });\n";
    for (code, line, cause, expected) in [
        ("throw new Error('no good');".to_owned(), 2, None, "no good"),
        ("design.add_part({ name: '' });".to_owned(), 2, Some("INVALID_ARGS"), "name"),
        ("\ndesign.add_part({ title: 'b' });".to_owned(), 3, Some("INVALID_ARGS"), "unknown field `title`"),
        ("undefined.part;".to_owned(), 2, None, "undefined"),
    ] {
        let error = bench.refused("run_script", json!({ "code": format!("{begin}{code}") }));
        assert_eq!(error.code, "SCRIPT_ERROR");
        assert_eq!((&error.details["line"], &error.details["cause"]), (&json!(line), &json!(cause)), "{error}");
        assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
    }
    let error = bench.refused("run_script", json!({ "code": format!("{begin}let = ;") }));
    assert_eq!((error.code.as_str(), &error.details["line"]), ("SCRIPT_ERROR", &json!(2)));
    let error = bench.refused("run_script", json!({ "code": "console.log('seen'); throw 1" }));
    assert_eq!(error.details["logs"], json!(["seen"]));
}

#[test]
fn t_script_02_a_refused_call_ends_the_script_with_all_that_it_says() {
    let bench = Bench::new();
    let code = "
        const { part } = design.add_part({ name: 'a' });
        design.delete_feature({ part, feature: '00000000-0000-4000-8000-000000000000' });
    ";
    let error = bench.refused("run_script", json!({ "code": code }));
    let id = "00000000-0000-4000-8000-000000000000";
    assert_eq!(error.message, format!("Line 3: feature {id} does not exist. Nothing was changed"));
    let expected = json!({ "line": 3, "cause": "NOT_FOUND", "logs": [], "what": "feature", "id": id });
    assert_eq!(error.details, expected);
}

#[test]
fn a_caught_refusal_leaves_the_rest_of_the_script_standing() {
    let bench = Bench::new();
    let code = "
        const { part } = design.add_part({ name: 'a' });
        try { design.add_part({ name: '' }) } catch (error) { return error.code }
    ";
    let ran = bench.change("run_script", json!({ "code": code }));
    assert_eq!(ran["result"], "INVALID_ARGS");
    assert_eq!(bench.snapshot().project.parts.len(), 1);
}

#[test]
fn a_script_checks_its_own_changes_before_it_keeps_them() {
    let bench = Bench::new();
    let cube = bench.add_box("Cube", [10.0, 10.0, 10.0]);
    let pair = |distance: f64| {
        let begin = format!("const part = {}, distance = {distance};", cube.part);
        begin
            + "
            const { assembly } = design.add_assembly({ name: 'Pair' });
            const placed = (x) => ({ part, placement: { translation: [x, 0, 0], rotation: [0, 0, 0, 1] } });
            const edits = [0, distance].map((x) => ({ type: 'add_instance', instance: placed(x) }));
            design.edit_assembly({ assembly, edits });
            const { overlaps } = design.check_interference({ assembly });
            if (overlaps.length) throw new Error('overlap of ' + overlaps[0].volume);
            const { drawing } = design.add_drawing({ name: 'Sheet' });
            return [design.get_bom({ assembly }).rows[0].quantity, design.get_drawing({ drawing }).views.length];
        "
    };
    let before = bench.revision();
    let error = bench.refused("run_script", json!({ "code": pair(7.5) }));
    assert!(error.message.contains("overlap of 250"), "{}", error.message);
    assert_eq!((bench.revision(), bench.snapshot().project.assemblies.len()), (before, 0));
    let ran = bench.change("run_script", json!({ "code": pair(10.0) }));
    assert_eq!(ran["result"], json!([2, 0]));
}

#[test]
fn t_script_06_scripts_get_no_scripts_files_pictures_or_history() {
    let bench = Bench::new();
    let offered = bench.change("run_script", json!({ "code": "return Object.keys(design).sort()" }));
    assert_eq!(
        offered["result"],
        json!([
            "add_assembly",
            "add_board",
            "add_circuit",
            "add_drawing",
            "add_feature",
            "add_part",
            "add_sketch",
            "arrange_board",
            "check_cable",
            "check_interference",
            "choose_for_export",
            "define_electronic_part",
            "delete_feature",
            "delete_item",
            "edit_assembly",
            "edit_board",
            "edit_circuit",
            "edit_drawing",
            "edit_electronic_part",
            "edit_feature",
            "edit_numbers",
            "edit_sketch",
            "find_shapes",
            "get_board",
            "get_bom",
            "get_circuit",
            "get_drawing",
            "get_library_item",
            "get_model",
            "get_problems",
            "get_topology",
            "make_part",
            "measure",
            "project_info",
            "rename_item",
            "search_library",
            "set_look",
            "set_units",
            "use_board_tool",
            "use_sketch_tool"
        ])
    );
    let error = bench.refused("run_script", json!({ "code": "design.run_script({ code: 'return 1' })" }));
    assert_eq!(error.code, "SCRIPT_ERROR");
}

#[test]
fn scripts_may_leave_the_revision_out_but_not_get_it_wrong() {
    let bench = Bench::new();
    let code = "design.add_part({ name: 'a', base_revision: 7 })";
    let error = bench.refused("run_script", json!({ "code": code }));
    assert_eq!(error.details["cause"], "STALE_REVISION");
    let code = "const { revision } = design.get_model(); design.add_part({ name: 'a', base_revision: revision })";
    bench.change("run_script", json!({ "code": code }));
}

#[test]
fn t_script_08_a_script_over_the_size_limit_is_refused() {
    let bench = Bench::new();
    let error = bench.refused("run_script", json!({ "code": " ".repeat(256 * 1024 + 1) }));
    assert_eq!(error.code, "INVALID_ARGS");
    bench.change("run_script", json!({ "code": " ".repeat(256 * 1024) }));
}

#[test]
fn t_script_09_a_cancelled_call_ends_its_script_and_takes_its_changes_back() {
    let bench = Bench::new();
    let (started, starting) = mpsc::channel();
    bench.session.subscribe(Box::new(move |event| {
        if matches!(event, SessionEvent::TransactionStarted { .. }) {
            started.send(()).unwrap();
        }
    }));
    let before = bench.state();
    let endless =
        json!({ "base_revision": bench.revision(), "code": "design.add_part({ name: 'a' }); while (true) {}" });
    let cancel = CancelFlag::default();
    thread::scope(|scope| {
        let script = scope.spawn(|| bench.tools.dispatch_cancellable("run_script", endless, &cancel).map(drop));
        starting.recv().unwrap();
        cancel.cancel();
        assert_eq!(script.join().unwrap().unwrap_err().code, "CANCELLED");
    });
    assert_eq!(bench.state(), before);
}

#[test]
fn t_script_09_an_edit_waits_for_the_script_and_a_cancel_rolls_it_back() {
    let bench = Bench::new();
    let (started, starting) = mpsc::channel();
    bench.session.subscribe(Box::new(move |event| {
        if matches!(event, SessionEvent::TransactionStarted { .. }) {
            started.send(()).unwrap();
        }
    }));
    let begun = Instant::now();
    let before = bench.revision();
    let endless = json!({ "base_revision": before, "code": "design.add_part({ name: 'a' }); while (true) {}" });
    thread::scope(|scope| {
        let script = scope.spawn(|| bench.call("run_script", endless));
        starting.recv().unwrap();
        let user = PartId::new();
        let session = &bench.session;
        let edit = scope.spawn(move || {
            let commands = vec![Command::AddPart { id: user, name: "By the user".into() }];
            let request = ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
            session.apply(request)
        });
        thread::sleep(Duration::from_millis(300));
        assert!(!edit.is_finished(), "the user's edit has to wait");
        assert_eq!(bench.revision(), before);

        bench.session.cancel_transaction();
        assert_eq!(script.join().unwrap().unwrap_err().code, "CANCELLED");
        assert_eq!(edit.join().unwrap().unwrap().revision, before + 1);
        let parts: Vec<_> = bench.snapshot().project.parts.iter().map(|part| part.id).collect();
        assert_eq!(parts, [user]);
    });
    assert!(begun.elapsed() < Duration::from_secs(5));
}
