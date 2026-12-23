//! A script reaches the tool host and nothing else.

mod support;

use allsmith_script_sandbox::{Limits, ScriptError, run};
use serde_json::json;
use support::{RecordingHost, failure, run_script, run_with};

#[test]
fn t_script_03_the_host_is_out_of_reach() {
    let cases = [
        ("require('fs')", "require is not defined"),
        ("await import('fs')", "could not load module 'fs'"),
        ("await import('std')", "could not load module 'std'"),
        ("await import('./project.json')", "could not load module 'project.json'"),
        ("import * as os from 'os'", "Unexpected token '*'"),
        ("fetch('http://127.0.0.1')", "fetch is not defined"),
        ("process.exit(1)", "process is not defined"),
        ("std.loadFile('x')", "std is not defined"),
        ("os.exec(['cmd'])", "os is not defined"),
        ("new Worker('x')", "Worker is not defined"),
        ("setTimeout(() => {}, 0)", "setTimeout is not defined"),
        ("Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0)", "cannot block in this thread"),
        ("(0, eval)('require')('fs')", "require is not defined"),
        ("new Function('return process')()", "process is not defined"),
        ("design.echo.constructor('return process')()", "process is not defined"),
    ];
    for (source, expected) in cases {
        let mut host = RecordingHost::default();
        match run_with(source, &mut host, Limits::default()) {
            Err(ScriptError::Failed { message, .. }) => assert_eq!(message, expected, "{source}"),
            other => panic!("{source}: {other:?}"),
        }
        assert_eq!(host.calls, [], "{source}");
    }
}

#[test]
fn t_script_03_only_two_globals_are_added_to_the_language() {
    let source = "return Object.getOwnPropertyNames(globalThis).filter((name) => /^[a-z]/.test(name)).sort()";
    let expected = [
        "console",
        "decodeURI",
        "decodeURIComponent",
        "design",
        "encodeURI",
        "encodeURIComponent",
        "escape",
        "eval",
        "globalThis",
        "isFinite",
        "isNaN",
        "parseFloat",
        "parseInt",
        "queueMicrotask",
        "undefined",
        "unescape",
    ];
    assert_eq!(run_script(source).unwrap().result, json!(expected));
}

#[test]
fn t_script_06_tools_the_host_does_not_offer_cannot_be_called() {
    let mut host = RecordingHost::default();
    let error = run_with("design.echo({});\ndesign.run_script({ code: '1' })", &mut host, Limits::default());
    assert_eq!(error.unwrap_err(), failure(2, None, "not a function"));
    assert_eq!(host.calls.len(), 1);
}

#[test]
fn t_script_07_runs_share_nothing() {
    let polluting = r#"
        globalThis.leak = 1;
        Array.prototype.leak = 1;
        Object.prototype.leak = 1;
        design.leak = 1;
        JSON.stringify = null;
        Promise.prototype.then = null;
    "#;
    run_script(polluting).unwrap();
    let source = "return [typeof leak, typeof [].leak, typeof {}.leak, typeof design.leak, typeof JSON.stringify, \
                  typeof Promise.prototype.then]";
    let clean = json!(["undefined", "undefined", "undefined", "undefined", "function", "function"]);
    assert_eq!(run_script(source).unwrap().result, clean);
}

#[test]
fn t_script_08_a_source_over_the_limit_is_refused_before_it_runs() {
    let command = "design.echo({});";
    let limit = 256 * 1024;
    let mut host = RecordingHost::default();
    let too_long = format!("{command}{}", " ".repeat(limit - command.len() + 1));
    let refused = run(&too_long, &mut host, Limits::default(), &Default::default());
    assert_eq!(refused.unwrap_err(), ScriptError::SourceTooLarge { limit });
    assert_eq!(host.calls, []);
    run(&too_long[..limit], &mut host, Limits::default(), &Default::default()).unwrap();
    assert_eq!(host.calls.len(), 1);
}
