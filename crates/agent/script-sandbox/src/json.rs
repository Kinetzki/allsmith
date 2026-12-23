use rquickjs::{CString, Coerced, Ctx, Error, Exception, Value};

/// JSON text leaves the engine's memory limit, so it gets its own.
const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;

pub fn from_js<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> rquickjs::Result<serde_json::Value> {
    let Some(text) = ctx.json_stringify(value)? else {
        return Ok(serde_json::Value::Null);
    };
    let text = in_engine(text)?;
    if text.len() > MAX_JSON_BYTES {
        return Err(Exception::throw_range(ctx, "the value is larger than 4 MB as JSON"));
    }
    serde_json::from_slice(text.as_bytes())
        .map_err(|error| Exception::throw_type(ctx, &format!("the value cannot be used as JSON: {error}")))
}

pub fn to_js<'js>(ctx: &Ctx<'js>, value: &serde_json::Value) -> rquickjs::Result<Value<'js>> {
    ctx.json_parse(value.to_string())
}

/// Objects as JSON, everything else, errors included, as JavaScript would print it. Cut like `copy`.
pub fn printable<'js>(ctx: &Ctx<'js>, value: Value<'js>, limit: usize) -> rquickjs::Result<String> {
    let is_plain_object = value.as_object().is_some_and(|object| !object.is_error() && !object.is_function());
    if is_plain_object && let Some(text) = ctx.json_stringify(value.clone())? {
        return copy(text, limit);
    }
    if value.is_symbol() {
        return Ok("Symbol()".to_owned());
    }
    copy(value.get::<Coerced<rquickjs::String>>()?.0, limit)
}

/// The first `limit` bytes and the rest of a character they end in. A copy is not under the engine's
/// memory limit, and a script can make a hundred of them from one long text.
pub fn copy(text: rquickjs::String<'_>, limit: usize) -> rquickjs::Result<String> {
    let text = in_engine(text)?;
    let bytes = text.as_bytes();
    let mut end = limit.min(bytes.len());
    while bytes.get(end).is_some_and(|byte| byte & 0b1100_0000 == 0b1000_0000) {
        end += 1;
    }
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

fn in_engine(text: rquickjs::String<'_>) -> rquickjs::Result<CString<'_>> {
    // The engine has thrown the reason by then, usually that its memory is used up.
    text.to_cstring().map_err(|_| Error::Exception)
}
