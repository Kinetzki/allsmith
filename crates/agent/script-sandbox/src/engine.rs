//! One script in one JavaScript engine, from source text to result.

use rquickjs::{
    Context, Ctx, Runtime, Value,
    context::{EvalOptions, intrinsic},
};

use crate::{
    Limits, ScriptError, bindings,
    failure::{FILE_NAME, Thrown},
    json,
    rejections::Rejections,
    runner::HostLink,
    stop::StopSignal,
};

const STACK_BYTES: usize = 1024 * 1024;
const GUARDS: &str = include_str!("guards.js");

/// Standard JavaScript only. `Performance` and `DOMException` belong to browsers.
type StandardObjects = (
    intrinsic::Date,
    intrinsic::Eval,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::Json,
    intrinsic::Proxy,
    intrinsic::MapSet,
    intrinsic::TypedArrays,
    intrinsic::Promise,
    intrinsic::WeakRef,
);

pub struct Script {
    pub source: String,
    pub tools: Vec<String>,
    pub tools_elsewhere: Vec<String>,
    pub limits: Limits,
    pub stop: StopSignal,
}

pub fn run(script: &Script, link: HostLink) -> Result<serde_json::Value, ScriptError> {
    let unavailable = |_| ScriptError::Failed {
        line: None,
        code: None,
        message: "the script engine could not be started".to_owned(),
    };
    let runtime = Runtime::new().map_err(unavailable)?;
    runtime.set_memory_limit(script.limits.memory_bytes);
    runtime.set_max_stack_size(STACK_BYTES);
    let stop = script.stop.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || stop.reason().is_some())));
    let rejections = Rejections::watch(&runtime);

    let context = Context::custom::<StandardObjects>(&runtime).map_err(unavailable)?;
    let outcome = context.with(|ctx| {
        let outcome = execute(&ctx, script, link, &rejections);
        rejections.clear();
        outcome
    });
    // A script that catches the error of its last call can still return something after its time.
    if let Some(reason) = script.stop.reason() {
        return Err(reason);
    }
    outcome.map_err(|thrown| {
        let lines = script.source.lines().count() as u32;
        thrown.into_error(lines, script.limits.memory_bytes)
    })
}

fn execute(
    ctx: &Ctx<'_>,
    script: &Script,
    link: HostLink,
    rejections: &Rejections,
) -> Result<serde_json::Value, Thrown> {
    let thrown = |error| Thrown::from_engine(ctx, error);
    ctx.eval::<(), _>(GUARDS).map_err(thrown)?;
    bindings::install(ctx, &script.tools, &script.tools_elsewhere, link).map_err(thrown)?;

    // Opening the wrapper on the first source line keeps the author's line numbers.
    let wrapped = format!("(async () => {{{}\n}})()", script.source);
    let mut options = EvalOptions::default();
    options.filename = Some(FILE_NAME.to_owned());
    let started: Value = ctx.eval_with_options(wrapped, options).map_err(thrown)?;
    // A stopped script fails its next reaction, which ends an endless chain of them too.
    ctx.drain_jobs().map_err(|failed| Thrown::from_job(ctx, &failed))?;

    let result = match started.as_promise() {
        Some(promise) => match promise.result::<Value>() {
            Some(result) => result.map_err(thrown)?,
            None => return Err(Thrown::message("the script waits for a promise that never settles")),
        },
        None => started,
    };
    if let Some(unhandled) = rejections.first() {
        return Err(unhandled);
    }
    json::from_js(ctx, result).map_err(thrown)
}
