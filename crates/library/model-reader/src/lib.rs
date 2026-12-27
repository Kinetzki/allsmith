//! Lets only those statements of a file with simulation models through that are known and harmless (A319).
//!
//! What comes out is written anew from what was understood, so nothing of the file gets to the simulator by itself.

mod bodies;
mod device;
mod element;
mod formula;
mod functions;
mod model;
mod names;
mod notes;
mod number;
mod order;
mod outline;
mod part;
mod refusal;
mod room;
mod spelling;
mod statement;
mod table;
mod trouble;
mod uses;
mod words;

pub use model::{Model, ModelFile, ModelKind};
pub use names::usable as usable_name;
pub use refusal::{LeftOut, Refused};
pub use statement::MAX_BYTES;

use std::mem;

use crate::{
    bodies::Functions,
    number::Number,
    outline::{Outline, Part},
    part::Parts,
    room::Room,
    statement::Statement,
    trouble::Trouble,
};

/// Fails when nothing in the file can be read. A model that cannot be used is among the refused ones instead.
pub fn read(file: &[u8]) -> Result<ModelFile, Refused> {
    read_some(file, |_| true)
}

/// Reads the lines of a model that was read before, because somebody could have changed them. Whatever is not as the
/// reader writes it is refused, or comes out as the reader writes it.
pub fn read_again(entry: &str, lines: &[String]) -> Result<Model, Refused> {
    let is_wanted = |name: &str| name.eq_ignore_ascii_case(entry);
    let ModelFile { models, refused, left_out } = read_some(lines.join("\n").as_bytes(), is_wanted)?;
    if let Some(refused) = refused.into_iter().next() {
        return Err(refused);
    }
    if let Some(LeftOut { line, statement }) = left_out.into_iter().next() {
        let reason = "this does not belong into the text of a model".to_owned();
        return Err(Refused { model: None, line: Some(line), statement, reason });
    }
    let model = models.into_iter().next().ok_or_else(|| Refused::whole(&format!("it has no model {entry}")))?;
    Ok(Model { notes: Vec::new(), ..model })
}

/// What a word means to the simulator, such as `100n` or `-1Meg`. None when it is anything but a number.
pub fn number(word: &str) -> Option<f64> {
    let (sign, digits) = word.strip_prefix('-').map_or((1.0, word), |digits| (-1.0, digits));
    let digits = word.strip_prefix('+').unwrap_or(digits);
    let (number, length) = Number::at_start(digits).ok()?;
    (length == digits.len()).then_some(sign * number.value())
}

/// The lines of a model with `mark` behind the name of each part. In a circuit no two models may have parts of the same
/// name: the simulator takes the pins and presets of one for those of the other, also inside parts that wrap them.
pub fn with_own_names(lines: &[String], mark: &str) -> Vec<String> {
    with_names(lines, |name| format!("{name}{mark}"))
}

/// The same with whatever `named` makes of the name of a part, which stands in several places.
pub fn with_names(lines: &[String], named: impl Fn(&str) -> String) -> Vec<String> {
    let renamed = |line: &String| {
        let words: Vec<&str> = line.split(' ').collect();
        let place = match words[0] {
            ".subckt" | ".ends" => 1,
            // Behind the name are only values.
            word if word.starts_with(['X', 'x']) => words.iter().rposition(|word| !word.contains('='))?,
            _ => return None,
        };
        let name = named(words.get(place)?);
        Some([&words[..place], &[&name], &words[place + 1..]].concat().join(" "))
    };
    lines.iter().map(|line| renamed(line).unwrap_or_else(|| line.clone())).collect()
}

fn read_some(file: &[u8], is_wanted: impl Fn(&str) -> bool) -> Result<ModelFile, Refused> {
    let text = statement::decoded(file).map_err(Refused::whole)?;
    let lines: Vec<&str> = text.split(['\n', '\r']).map(str::trim).collect();
    let statements = statement::split(&lines).map_err(Refused::whole)?;
    let mut outline = Outline::of(&statements)?;
    let mut refused = mem::take(&mut outline.refused);
    let mut left_out = mem::take(&mut outline.left_out);
    let all = outline.models();
    if all.is_empty() && refused.is_empty() {
        return Err(Refused::whole("there is no model in it"));
    }
    let room = Room::default();
    let functions = Functions::of(&outline, &room);
    let parts = Parts::of(&outline, &functions, &room);
    let used = outline.used_by_others();
    let mut models = Vec::new();
    for at in all {
        let found = if is_wanted(&outline.parts[at].name) {
            let (is_used_by_others, notes) = (used.contains(&at), notes_of(&outline.parts[at], &statements, &lines));
            model(&outline, &parts, at).map(|model| Some(Model { is_used_by_others, notes, ..model }))
        } else {
            parts.written(at).map(|_| None)
        };
        match found {
            Ok(model) => models.extend(model),
            Err(trouble) => refused.push(refusal(&outline, at, trouble)),
        }
    }
    refused.sort_by_key(|refused| refused.line);
    left_out.sort_by_key(|left_out| left_out.line);
    Ok(ModelFile { models, refused, left_out })
}

/// The one that a part is.
fn model(outline: &Outline, parts: &Parts, at: usize) -> Result<Model, Trouble> {
    let Part { name, pins, .. } = &outline.parts[at];
    let written = parts.written(at)?;
    Ok(Model {
        name: name.clone(),
        kind: written.kind,
        pins: pins.clone(),
        lines: parts.text(at)?,
        needs: written.needs(),
        presets: written.presets.clone(),
        is_used_by_others: false,
        notes: Vec::new(),
    })
}

/// Below a `.subckt` they can go on until its first element, but what stands below a `.model` belongs to the next one.
fn notes_of(part: &Part, statements: &[Statement], lines: &[&str]) -> Vec<String> {
    let first = statements[part.head].line - 1;
    let end =
        if part.is_wrapper { first } else { statements.get(part.head + 1).map_or(lines.len(), |next| next.line - 1) };
    notes::around(lines, first, end)
}

/// Of the model `at`, for a reason that can lie in a part that it uses.
fn refusal(outline: &Outline, at: usize, trouble: Trouble) -> Refused {
    let Trouble { statement, mut reason, part } = trouble;
    if part != at && part != 0 {
        reason = format!("{reason}, in the part {}, which it uses", outline.parts[part].name);
    }
    let name = Some(outline.parts[at].name.as_str()).filter(|name| !name.is_empty());
    Refused::at(name, &outline.statements[statement], &reason)
}
