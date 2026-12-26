//! The two globals a script gets besides standard JavaScript: `design` and `console`.

use std::{cell::RefCell, rc::Rc, sync::mpsc::Sender};

use rquickjs::{Ctx, Exception, Function, Object, Value, prelude::Rest};

use crate::{
    HostError,
    console::LogBudget,
    json,
    runner::{Event, HostLink},
};

pub fn install(ctx: &Ctx<'_>, tools: &[String], elsewhere: &[String], link: HostLink) -> rquickjs::Result<()> {
    let globals = ctx.globals();
    globals.set("console", console(ctx, link.events.clone())?)?;

    let link = Rc::new(link);
    let design = Object::new(ctx.clone())?;
    for tool in tools {
        design.set(tool.as_str(), tool_function(ctx, tool.clone(), link.clone())?)?;
    }
    for tool in elsewhere {
        // Unlike `set`, this keeps it out of `Object.keys`.
        design.prop(tool.as_str(), tool_function(ctx, tool.clone(), link.clone())?)?;
    }
    globals.set("design", design)
}

fn tool_function<'js>(ctx: &Ctx<'js>, tool: String, link: Rc<HostLink>) -> rquickjs::Result<Function<'js>> {
    let name = tool.clone();
    let call = move |ctx: Ctx<'js>, arguments: Rest<Value<'js>>| -> rquickjs::Result<Value<'js>> {
        let arguments = arguments_object(&ctx, &tool, arguments.0)?;
        let result = link.call(&tool, arguments);
        match result {
            Ok(value) => json::to_js(&ctx, &value),
            Err(error) => Err(throw_host_error(&ctx, &error)),
        }
    };
    Function::new(ctx.clone(), call)?.with_name(name)
}

fn arguments_object<'js>(
    ctx: &Ctx<'js>,
    tool: &str,
    arguments: Vec<Value<'js>>,
) -> rquickjs::Result<serde_json::Value> {
    let single = match <[Value<'js>; 1]>::try_from(arguments) {
        Ok([value]) => json::from_js(ctx, value)?,
        Err(none) if none.is_empty() => serde_json::Value::Object(serde_json::Map::new()),
        Err(_) => serde_json::Value::Null,
    };
    if single.is_object() {
        Ok(single)
    } else {
        Err(Exception::throw_type(ctx, &format!("design.{tool} takes one arguments object")))
    }
}

fn throw_host_error(ctx: &Ctx<'_>, error: &HostError) -> rquickjs::Error {
    let thrown = Exception::from_message(ctx.clone(), &error.message).and_then(|exception| {
        exception.as_object().set("code", error.code.as_str())?;
        Ok(exception)
    });
    match thrown {
        Ok(exception) => exception.throw(),
        Err(error) => error,
    }
}

impl HostLink {
    fn call(&self, tool: &str, arguments: serde_json::Value) -> Result<serde_json::Value, HostError> {
        let gone = || HostError { code: "STOPPED".to_owned(), message: "the script was stopped".to_owned() };
        self.events.send(Event::Call { tool: tool.to_owned(), arguments }).map_err(|_| gone())?;
        self.replies.recv().map_err(|_| gone())?
    }
}

fn console<'js>(ctx: &Ctx<'js>, events: Sender<Event>) -> rquickjs::Result<Object<'js>> {
    let budget = RefCell::new(LogBudget::default());
    let log = move |ctx: Ctx<'js>, values: Rest<Value<'js>>| -> rquickjs::Result<()> {
        // Not borrowed while values are printed, because that can run script code that prints as well.
        let Some(room) = budget.borrow().room() else { return Ok(()) };
        let mut line = String::new();
        for (index, value) in values.0.into_iter().enumerate() {
            if index > 0 {
                line.push(' ');
            }
            // One byte too many is enough to see that the line does not fit.
            line.push_str(&json::printable(&ctx, value, room + 1)?);
            if line.len() > room {
                break;
            }
        }
        if let Some(line) = budget.borrow_mut().admit(line) {
            // The caller may have stopped listening. The script is about to end then.
            let _ = events.send(Event::Log(line));
        }
        Ok(())
    };
    let console = Object::new(ctx.clone())?;
    console.set("log", Function::new(ctx.clone(), log)?.with_name("log")?)?;
    Ok(console)
}
