//! Prototype P3: nothing a script does can hang or end the process.

use std::{
    cell::Cell,
    thread,
    time::{Duration, Instant},
};

use allsmith_script_sandbox::{CancelFlag, HostError, Limits, ScriptError, ToolHost, run};
use serde_json::{Value, json};

use crate::support::{RecordingHost, failure, run_script, run_with};

fn short() -> Limits {
    Limits { time: Duration::from_millis(200), ..Limits::default() }
}

#[test]
#[ignore = "slow"]
fn t_script_04_runaway_code_is_stopped_at_the_time_limit() {
    let cases = [
        ("loop", "while (true) {}"),
        ("loop that catches everything", "for (;;) { try { while (true) {} } catch {} finally {} }"),
        ("promise chain", "const f = () => Promise.resolve().then(f, f); return f()"),
        ("await loop", "while (true) { try { await null } catch {} }"),
        ("regex backtracking", "/^(a+)+$/.test('a'.repeat(40) + 'b')"),
        ("endless iterator", "new Set({ [Symbol.iterator]: () => ({ next: () => ({ done: false }) }) })"),
        ("array-like scan", "Array.prototype.indexOf.call({ length: 2 ** 53 - 1 }, 1)"),
        ("host calls", "while (true) design.echo({})"),
        ("result conversion", "return { toJSON() { while (true) {} } }"),
        (
            "error message",
            "const e = new Error(); Object.defineProperty(e, 'message', { get() { while (true) {} } }); throw e",
        ),
        ("generated code", "new Function('while (true) {}')()"),
        ("closing the wrapper", "}); while (true) {} (async () => {"),
    ];
    for (name, source) in cases {
        let started = Instant::now();
        let error = run_with(source, &mut RecordingHost::default(), short()).unwrap_err();
        assert_eq!(error, ScriptError::Timeout { limit: Duration::from_millis(200) }, "{name}");
        let elapsed = started.elapsed();
        assert!(elapsed >= Duration::from_millis(200) && elapsed < Duration::from_secs(2), "{name}: {elapsed:?}");
    }
}

/// Its only tool takes longer than the script may, and fails.
struct SlowHost;

impl ToolHost for SlowHost {
    fn tools(&self) -> Vec<String> {
        vec!["build".to_owned()]
    }

    fn call(&mut self, _tool: &str, _arguments: Value) -> Result<Value, HostError> {
        thread::sleep(Duration::from_millis(300));
        Err(HostError { code: "CANCELLED".to_owned(), message: "the operation ran out of time".to_owned() })
    }
}

#[test]
fn t_script_04_catching_the_error_of_a_call_that_took_too_long_does_not_help() {
    let source = "try { design.build({}) } catch {} return 'done'";
    let outcome = run(source, &mut SlowHost, short(), &CancelFlag::default());
    assert_eq!(outcome.unwrap_err(), ScriptError::Timeout { limit: Duration::from_millis(200) });
}

#[test]
#[ignore = "slow"]
fn t_script_04_the_real_defaults_stop_a_loop_after_30_seconds_and_a_256_mb_script() {
    let started = Instant::now();
    assert_eq!(run_script("while (true) {}").unwrap_err(), ScriptError::Timeout { limit: Duration::from_secs(30) });
    let elapsed = started.elapsed();
    assert!(elapsed >= Duration::from_secs(30) && elapsed < Duration::from_secs(33), "{elapsed:?}");

    assert_eq!(run_script("return new Uint8Array(200e6).length").unwrap().result, json!(200_000_000));
    let error = run_script("return new Uint8Array(270e6).length").unwrap_err();
    assert_eq!(error, ScriptError::OutOfMemory { limit_bytes: 268_435_456 });
}

/// These built-ins ignore the stop signal while they walk billions of missing entries.
#[test]
fn t_script_04_scans_of_absurdly_long_arrays_are_refused() {
    let claims = "const a = []; a.length = 2 ** 32 - 1;";
    let cases = ["a.reverse()", "a.sort()", "a.join('')", "a.slice()", "a.flat()", "String(a)", "[].concat(a)"];
    for call in cases {
        let error = run_with(&format!("{claims} {call}"), &mut RecordingHost::default(), short()).unwrap_err();
        assert_eq!(error, failure(1, None, "the array is longer than 16777216 entries"), "{call}");
    }
    let normal = "const a = [3, 1, 2]; return [a.toSorted(), a.concat([4]), a.slice(1), a.join('-'), a.sort.length]";
    assert_eq!(run_script(normal).unwrap().result, json!([[1, 2, 3], [3, 1, 2, 4], [1, 2], "3-1-2", 1]));
}

#[test]
#[ignore = "slow"]
fn t_script_05_memory_bombs_are_stopped() {
    let limits = Limits { memory_bytes: 32 * 1024 * 1024, ..Limits::default() };
    let cases = [
        ("big arrays", "const a = []; while (true) a.push(new Array(1000).fill(1.5))"),
        ("one huge buffer", "new Uint8Array(1e9)"),
        ("nested objects", "let o = null; while (true) o = { o }"),
        ("map", "const m = new Map(); for (let i = 0; ; i++) m.set(i, { i })"),
        ("pending promises", "let p = Promise.resolve(); while (true) p = p.then(() => 1)"),
    ];
    for (name, source) in cases {
        let error = run_with(source, &mut RecordingHost::default(), limits).unwrap_err();
        assert_eq!(error, ScriptError::OutOfMemory { limit_bytes: 32 * 1024 * 1024 }, "{name}");
    }
}

#[test]
fn t_script_05_deep_recursion_is_an_error() {
    let cases = [
        ("function", "function f() { f() } f()"),
        ("async function", "async function f() { await f() } await f()"),
        ("getter", "const o = { get x() { return this.x } }; o.x"),
        ("through a built-in", "function f() { return [1].map(f) } f()"),
        ("nested source", "eval('('.repeat(100000) + ')'.repeat(100000))"),
        ("nested JSON", "JSON.parse('['.repeat(1000000) + ']'.repeat(1000000))"),
    ];
    for (name, source) in cases {
        let error = run_script(source).unwrap_err();
        assert_eq!(error, failure(1, None, "Maximum call stack size exceeded"), "{name}");
    }
    assert_eq!(run_script("return 1").unwrap().result, json!(1));
}

/// Running out of memory at an awkward moment must never reach an `abort` inside the engine.
#[test]
fn t_script_05_every_memory_limit_ends_in_a_result_or_an_error() {
    let source = r#"
        const keep = [];
        async function f(n) { keep.push(new Array(20).fill(n)); await null; if (n) await f(n - 1); }
        await f(60);
        try { design.refuse({ keep }) } catch (e) { keep.push(e.message) }
        return JSON.stringify(keep).length;
    "#;
    let mut finished = 0;
    for memory_bytes in (60_000..700_000).step_by(3_301) {
        let limits = Limits { memory_bytes, ..Limits::default() };
        finished += u32::from(run_with(source, &mut RecordingHost::default(), limits).is_ok());
    }
    assert!(finished > 0 && finished < 194, "{finished} runs finished, so the sweep missed the boundary");
}

#[test]
fn t_script_09_another_thread_can_cancel() {
    let cancel = CancelFlag::default();
    let started = Instant::now();
    let outcome = thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(100));
            cancel.cancel();
        });
        run("while (true) design.echo({})", &mut RecordingHost::default(), Limits::default(), &cancel)
    });
    assert_eq!(outcome.unwrap_err(), ScriptError::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn t_script_09_a_cancelled_script_makes_no_further_changes() {
    let cancel = CancelFlag::default();
    cancel.cancel();
    let mut host = RecordingHost::default();
    let outcome = run("design.echo({})", &mut host, Limits::default(), &cancel);
    assert_eq!(outcome.unwrap_err(), ScriptError::Cancelled);
    assert_eq!(host.calls, []);
}

/// Says that it was cancelled from the third question on.
#[derive(Default)]
struct CancellingHost(Cell<u32>);

impl ToolHost for CancellingHost {
    fn tools(&self) -> Vec<String> {
        Vec::new()
    }

    fn call(&mut self, tool: &str, _arguments: Value) -> Result<Value, HostError> {
        panic!("{tool} was called")
    }

    fn is_cancelled(&self) -> bool {
        self.0.replace(self.0.get() + 1) >= 2
    }
}

#[test]
fn t_script_09_the_host_can_cancel_a_script_that_calls_nothing() {
    let started = Instant::now();
    let outcome = run("while (true) {}", &mut CancellingHost::default(), Limits::default(), &CancelFlag::default());
    assert_eq!(outcome.unwrap_err(), ScriptError::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(2));
}
