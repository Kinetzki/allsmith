//! What a script can say and what comes back.

mod support;

use allsmith_script_sandbox::{Limits, ScriptError};
use serde_json::{Value, json};
use support::{RecordingHost, failure, run_script, run_with};

#[test]
fn t_script_01_commands_reach_the_host_in_order() {
    let mut host = RecordingHost::default();
    let source = r#"
        const made = [];
        for (const size of [10, 20.5]) made.push(design.echo({ size, tags: ["a"], on: true, none: null }));
        return made;
    "#;
    let output = run_with(source, &mut host, Limits::default()).unwrap();
    let first = json!({ "size": 10, "tags": ["a"], "on": true, "none": null });
    let second = json!({ "size": 20.5, "tags": ["a"], "on": true, "none": null });
    assert_eq!(host.calls, [("echo".to_owned(), first.clone()), ("echo".to_owned(), second.clone())]);
    assert_eq!(output.result, json!([{ "echoed": first }, { "echoed": second }]));
}

#[test]
fn a_top_level_return_becomes_the_result() {
    let cases = [
        ("return 1 + 1", json!(2)),
        ("const x = await Promise.resolve(5); return x", json!(5)),
        ("return { a: undefined, b: NaN, c: [undefined], d: 'ü' }", json!({ "b": null, "c": [null], "d": "ü" })),
        ("1 + 1", Value::Null),
        ("", Value::Null),
        ("return 1 // trailing comment", json!(1)),
    ];
    for (source, expected) in cases {
        assert_eq!(run_script(source).unwrap().result, expected, "{source}");
    }
}

#[test]
fn t_script_02_errors_carry_the_line_the_author_sees() {
    let cases = [
        ("throw new Error('first')", failure(1, None, "first")),
        ("\n\nthrow new TypeError('third')", failure(3, None, "third")),
        ("const a = 1;\nconst b = ;", failure(2, None, "unexpected token in expression: ';'")),
        (
            "if (true) {\n  design.echo({});",
            failure(2, None, "the script ends too early, a bracket or brace is not closed"),
        ),
        ("design.echo({});\ndesign.refuse({});", failure(2, Some("BUILD_FAILED"), "the fillet is too large")),
        (
            "function f() {\n  design.refuse({});\n}\n\nf();",
            failure(2, Some("BUILD_FAILED"), "the fillet is too large"),
        ),
        (
            "await null;\nawait (async () => {\n  design.refuse({});\n})();",
            failure(3, Some("BUILD_FAILED"), "the fillet is too large"),
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(run_script(source).unwrap_err(), expected, "{source}");
    }
}

#[test]
fn long_error_texts_are_cut() {
    let source = "throw Object.assign(new Error('é'.repeat(5000)), { code: 'C'.repeat(5000) })";
    assert_eq!(run_script(source).unwrap_err(), failure(1, Some(&"C".repeat(64)), &"é".repeat(1000)));
    assert_eq!(
        run_script("throw 'x'.repeat(5000)").unwrap_err(),
        ScriptError::Failed { line: None, code: None, message: "x".repeat(2000) }
    );
}

#[test]
fn t_script_02_a_failure_nobody_awaits_still_fails_the_script() {
    let error = run_script("(async () => { design.refuse({}) })();\nreturn 'done'").unwrap_err();
    assert_eq!(error, failure(1, Some("BUILD_FAILED"), "the fillet is too large"));
}

#[test]
fn a_script_can_catch_a_refused_command() {
    let source = "try { design.refuse({}) } catch (e) { return [e.code, e.message, e instanceof Error] }";
    assert_eq!(run_script(source).unwrap().result, json!(["BUILD_FAILED", "the fillet is too large", true]));
}

#[test]
fn a_rejection_handled_later_is_not_a_failure() {
    let source = "const p = Promise.reject(new Error('x')); await null; try { await p } catch { return 'handled' }";
    assert_eq!(run_script(source).unwrap().result, json!("handled"));
}

#[test]
fn commands_take_exactly_one_object() {
    for source in ["design.echo(1)", "design.echo({}, {})", "design.echo([1])", "design.echo(null)"] {
        let mut host = RecordingHost::default();
        let error = run_with(source, &mut host, Limits::default()).unwrap_err();
        assert_eq!(error, failure(1, None, "design.echo takes one arguments object"), "{source}");
        assert_eq!(host.calls, [], "{source}");
    }
    assert_eq!(run_script("return design.echo()").unwrap().result, json!({ "echoed": {} }));
}

#[test]
fn console_output_is_returned_and_survives_a_failure() {
    let mut host = RecordingHost::default();
    let source = "console.log('size', 5, { a: [1] }, new Error('e'));\nthrow new Error('end')";
    let error = run_with(source, &mut host, Limits::default()).unwrap_err();
    assert_eq!(error, failure(2, None, "end"));
    assert_eq!(host.logs, [r#"size 5 {"a":[1]} Error: e"#]);
    assert_eq!(run_script("console.log('one'); console.log('two')").unwrap().logs, ["one", "two"]);
}

#[test]
fn console_output_is_bounded() {
    let logs = run_script("for (let i = 0; i < 5000; i++) console.log(i)").unwrap().logs;
    assert_eq!(logs.len(), 1001);
    assert_eq!(logs[1000], "(further output was dropped)");

    let logs = run_script("console.log('ü'.repeat(32_768)); console.log('ü'); console.log('later')").unwrap().logs;
    assert_eq!(logs, ["ü".repeat(32_768).as_str(), "(further output was dropped)"]);
}

#[test]
fn printing_can_print_again() {
    let source = "console.log('outer', { toJSON() { console.log('inner'); return 1 } })";
    assert_eq!(run_script(source).unwrap().logs, ["inner", "outer 1"]);
}

#[test]
fn half_a_character_does_not_stop_the_printing() {
    let logs = run_script("console.log('a\\ud800b')").unwrap().logs;
    assert!(logs[0].starts_with("a\u{fffd}") && logs[0].ends_with('b'), "{logs:?}");
}

#[test]
fn results_that_are_not_json_are_refused() {
    let cases = [
        ("const a = {}; a.a = a; return a", "circular reference"),
        ("return 'x'.repeat(5_000_000)", "the value is larger than 4 MB as JSON"),
        ("await new Promise(() => {})", "the script waits for a promise that never settles"),
    ];
    for (source, expected) in cases {
        match run_script(source).unwrap_err() {
            ScriptError::Failed { message, .. } => assert_eq!(message, expected, "{source}"),
            other => panic!("{source}: {other:?}"),
        }
    }
}
