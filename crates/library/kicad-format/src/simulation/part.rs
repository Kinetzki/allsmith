//! Finds out how one part behaves, from its fields and its value, as KiCad does.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{
    Behavior, ModelCopy, ModelText, Passive, Quantity, SimulationModel, SimulationModelId, Symbol,
};
use allsmith_model_reader::{Model, ModelKind, read_again};

use super::{
    built_in::{self, ENDS, Text},
    fields::Fields,
    model_file::{Joined, Ours, is_text_of},
    notation::{in_spice, number, written},
    params::Params,
    pins::{self, Names, Others},
    shelf::{self, Shelf},
    sources::Drawn,
};

/// Of the name that a model gets from the value of a part.
const MAX_NAME: usize = 60;
/// Of pins at an element that somebody has written.
const MAX_NETS: usize = 100;
/// What KiCad calls the fourth pin of a transistor. The line of a model does not say what it is connected to.
const FOURTH_PIN: [&str; 3] = ["<S>", "<B>", "4"];

pub struct Part<'p> {
    pub fields: &'p Fields,
    /// The letters of its reference, such as `R`.
    pub prefix: &'p str,
    pub value: &'p str,
    pub symbol: &'p Symbol,
}

#[derive(Debug)]
pub enum Found {
    /// Nobody says how it behaves.
    Nothing,
    /// As its value says.
    ByValue,
    Model {
        model: SimulationModelId,
        copies: Vec<ModelCopy>,
    },
    Source(Drawn, Ends),
}

/// The numbers of a source's pins.
#[derive(Debug, Clone, PartialEq)]
pub struct Ends {
    /// Where its voltage is higher, or where its current flows into the circuit.
    pub plus: String,
    pub minus: String,
}

/// Says why not when a part has a model that cannot be used. The model itself is on the shelf even so if only its pins
/// are not clear.
pub fn find(part: &Part<'_>, shelf: &mut Shelf<'_>) -> Result<Found, String> {
    let Fields { device, kind, library, name, params, .. } = part.fields;
    if device == "IBIS" || library.to_lowercase().ends_with(".ibs") {
        return Err("IBIS models are not supported".to_owned());
    }
    let read = Params::read(params);
    let not_understood = || not_understood(params);
    match (device.as_str(), kind.as_str()) {
        _ if !library.is_empty() => {
            let from = InFile { path: library, name, params: read.ok_or_else(not_understood)?, is_in_order: false };
            from_file(part, shelf, &from)
        }
        ("", _) => by_value(part, shelf),
        ("SPICE", _) => element(part, shelf, &read.ok_or_else(not_understood)?),
        ("R", "POT") => potentiometer(part, shelf, &read.ok_or_else(not_understood)?),
        ("R" | "C" | "L", _) => passive_by_params(part, shelf, read.as_ref()),
        ("V" | "I", _) => {
            let drawn = match &read {
                Some(params) => Drawn::from_params(device == "I", kind, params, part.value)?,
                None => Drawn::from_text(device == "I", params).ok_or_else(not_understood)?,
            };
            source(part, drawn)
        }
        ("SUBCKT", _) => Err("it names no file with its model".to_owned()),
        _ => {
            let has_last = pins::pairs(&part.fields.pins).any(|(_, pin)| matches!(pin, "S" | "<S>" | "B" | "4"));
            let has_last = has_last && pins::pairs(&part.fields.pins).count() > 3;
            let not_known = || format!("KiCad's {device} {kind} is not supported").replace("  ", " ");
            let params = read.ok_or_else(not_understood)?;
            // Without numbers it is the same for all parts of its kind, whatever their values are.
            let name = if params.is_empty() { device } else { part.value };
            let entry = entry(device.chars().next().unwrap_or('X'), name);
            let text = built_in::device(&entry, device, kind, &params, has_last);
            built(part, shelf, text.ok_or_else(not_known)?, !params.is_empty())
        }
    }
}

/// A source whose signal no test setup can have, as a model with the source in it.
pub fn source_as_model(part: &Part<'_>, shelf: &mut Shelf<'_>, drawn: &Drawn) -> Result<Found, String> {
    let letter = if drawn.is_current { 'I' } else { 'V' };
    built(part, shelf, Text::element(&entry(letter, part.value), letter, pins::names(&ENDS), &drawn.text()), true)
}

/// What KiCad concludes when no field says anything.
fn by_value(part: &Part<'_>, shelf: &mut Shelf<'_>) -> Result<Found, String> {
    if part.value.is_empty() || pins::numbers(part.symbol).len() != 2 {
        return Ok(Found::Nothing);
    }
    match part.prefix.chars().next() {
        Some(letter @ ('R' | 'C' | 'L')) => {
            // Most values are not meant for a simulation, so it is not worth a word when one cannot be used.
            let found = passive(part, shelf, letter, size_of(letter, part.value), part.value);
            Ok(found.unwrap_or(Found::Nothing))
        }
        Some(letter @ ('V' | 'I')) if part.prefix.len() == 1 => {
            let drawn = Drawn::from_text(letter == 'I', part.value);
            source(part, drawn.ok_or_else(|| not_understood(part.value))?)
        }
        _ => Ok(Found::Nothing),
    }
}

fn not_understood(text: &str) -> String {
    format!("`{text}` is not understood")
}

fn source(part: &Part<'_>, drawn: Drawn) -> Result<Found, String> {
    let names = pins::names(&ENDS);
    let copy = if part.fields.pins.is_empty() {
        pins::in_order(&names, part.symbol)?
    } else {
        pins::said(&part.fields.pins, &names, part.symbol, Others::InOrder)?
    };
    let [Some(first), Some(second)] = ENDS.map(|(_, own)| copy.get(own).cloned()) else {
        return Err("a source has two pins".to_owned());
    };
    // The current of KiCad's sources flows into their first pin, through them and out of the second.
    let (plus, minus) = if drawn.is_current { (second, first) } else { (first, second) };
    Ok(Found::Source(drawn, Ends { plus, minus }))
}

fn passive_by_params(part: &Part<'_>, shelf: &mut Shelf<'_>, params: Option<&Params>) -> Result<Found, String> {
    let device = &part.fields.device;
    let letter = device.chars().next().unwrap_or('R');
    let is_size = |params: &&Params| {
        params.flags.is_empty() && params.values.iter().all(|(name, _)| name.eq_ignore_ascii_case(device))
    };
    match params.filter(is_size).map(|params| params.get(device)) {
        Some(Some(size)) => passive(part, shelf, letter, number(size), size),
        // The size is the value, or nobody has given one yet.
        Some(None) => {
            let by_value = passive(part, shelf, letter, size_of(letter, part.value), part.value);
            Ok(by_value.unwrap_or(Found::Nothing))
        }
        // KiCad gives a text that it does not understand to its simulator.
        None => passive(part, shelf, letter, None, &part.fields.params),
    }
}

/// Of the value of a part.
fn size_of(letter: char, value: &str) -> Option<f64> {
    let passive = Passive::from_prefix(letter.encode_utf8(&mut [0; 4]))?;
    // In old schematics, all letters are large.
    let in_small = || (!value.contains('M')).then(|| value.to_lowercase());
    passive.read(value).or_else(|| passive.read(&in_small()?)).map(Quantity::get)
}

/// `text` is what the simulator would get, for a size that is no number.
fn passive(
    part: &Part<'_>,
    shelf: &mut Shelf<'_>,
    letter: char,
    size: Option<f64>,
    text: &str,
) -> Result<Found, String> {
    // Here the symbol says what a part is, and in KiCad its reference.
    let known = Passive::from_prefix(&part.symbol.prefix).filter(|_| part.symbol.prefix.starts_with(letter));
    let known = known.and_then(|passive| passive.read(part.value)).map(Quantity::get);
    let entry = entry(letter, part.value);
    match size {
        Some(size) if known == Some(size) => Ok(Found::ByValue),
        Some(size) => built(part, shelf, built_in::passive(&entry, letter, size), true),
        // Nobody knows whether `10` at a capacitor is meant as picofarads.
        None if number(text).is_some() => Err(format!("`{text}` has no unit")),
        None => built(part, shelf, Text::element(&entry, letter, pins::names(&ENDS), text), true),
    }
}

fn potentiometer(part: &Part<'_>, shelf: &mut Shelf<'_>, params: &Params) -> Result<Found, String> {
    let given = |name: &str| {
        let read = |text: &str| number(text).ok_or_else(|| format!("`{name}={text}` is not a number"));
        params.get(name).map(read).transpose()
    };
    let resistance = given("r")?.or_else(|| size_of('R', part.value));
    // One from the library, to which nobody has given a value yet.
    let Some(resistance) = resistance else { return Ok(Found::Nothing) };
    let text = built_in::potentiometer(&entry('R', part.value), resistance, given("pos")?.unwrap_or(0.5));
    built(part, shelf, text, true)
}

/// A line for the simulator, of which somebody has written all that stands behind the nets.
fn element(part: &Part<'_>, shelf: &mut Shelf<'_>, params: &Params) -> Result<Found, String> {
    let [kind, model, library] = ["type", "model", "lib"].map(|name| params.get(name).unwrap_or_default().trim());
    let letter = kind.chars().next().filter(char::is_ascii_alphabetic).ok_or("it does not say what it is")?;
    let letter = letter.to_ascii_uppercase();
    let is_current = letter == 'I';
    let drawn = || Drawn::from_text(is_current, &in_spice(model)).filter(|_| "VI".contains(letter));
    match letter {
        _ if !library.is_empty() => {
            let (name, params) = model.split_once(char::is_whitespace).unwrap_or((model, ""));
            let params = Params::read(params).ok_or_else(|| format!("`{model}` is not understood"))?;
            from_file(part, shelf, &InFile { path: library, name, params, is_in_order: true })
        }
        'R' | 'C' | 'L' => passive(part, shelf, letter, number(model), model),
        _ => match drawn() {
            Some(drawn) => source(part, drawn),
            None => {
                let numbers = pins::numbers(part.symbol).len();
                let said = pins::pairs(&part.fields.pins).filter_map(|(_, pin)| pin.parse().ok()).max();
                let nets: Vec<String> =
                    (1..=said.unwrap_or(numbers).min(MAX_NETS)).map(|index: usize| index.to_string()).collect();
                let names = pins::own_names(&nets);
                let text = Text::element(&entry(letter, part.value), letter, names, &in_spice(model));
                built(part, shelf, Text { others: Others::Open, ..text }, true)
            }
        },
    }
}

/// `has_numbers` says whether there are more than the usual ones of its kind.
fn built(part: &Part<'_>, shelf: &mut Shelf<'_>, text: Text, has_numbers: bool) -> Result<Found, String> {
    let Text { entry, lines, names, others, size } = text;
    let model = read_again(&entry, &lines).map_err(|refused| shelf::reason(&refused))?;
    if let Some(net) = net_outside(&model) {
        return Err(format!("its formula asks for `{net}`, which is not one of its pins"));
    }
    let name = match model.kind {
        _ if has_numbers => called(part),
        ModelKind::Part => part.fields.device.clone(),
        kind => kind.to_string(),
    };
    let values = size.map(quantity).transpose()?.into_iter().flat_map(|size| {
        let names = model.needs.iter();
        names.map(move |name| (name.clone(), size))
    });
    let values = values.collect();
    let in_order = names.is_some() || is_passive(model.kind);
    let names = names.unwrap_or_else(|| pins::names_of(&model));
    let text = complete(model, None, values)?;
    let behavior = if has_numbers { Behavior::File(text) } else { Behavior::Generic(text) };
    let model = shelf.put(&name, behavior)?;
    with_pins(part, model, &names, others, in_order)
}

/// A model that a field names.
struct InFile<'p> {
    path: &'p str,
    name: &'p str,
    params: Params,
    /// Whether KiCad takes the pins one after the other when no field says more about them.
    is_in_order: bool,
}

fn from_file(part: &Part<'_>, shelf: &mut Shelf<'_>, from: &InFile<'_>) -> Result<Found, String> {
    let called = shelf::file_name(from.path);
    let is_it = |name: &str| name.eq_ignore_ascii_case(from.name);
    let file = shelf.file(from.path)?;
    let Some(model) = file.models.iter().find(|model| is_it(&model.name)) else {
        let refused = file.refused.iter().find(|refused| refused.model.as_deref().is_some_and(is_it));
        return Err(match refused {
            Some(refused) => format!("{called}: {refused}"),
            None if from.name.is_empty() => format!("it does not say which of the models in {called} it has"),
            None => format!("{called} has no model {}", from.name),
        });
    };
    let about = |reason: String| format!("{called}: {}: {reason}", from.name);
    let (mut params, mut inside) = (from.params.clone(), None);
    let model = match Joined::read(model, file) {
        Some(Joined { model: joined, copies, changed }) => {
            // They stand in a line of the simulator, and those of the field count more.
            let changed = changed.into_iter().map(|(name, text)| {
                let value = allsmith_model_reader::number(&text).map_or(text, written);
                (name, value)
            });
            params.values.splice(..0, changed);
            inside = Some((pins::own_names(&model.pins), copies));
            joined
        }
        None => model,
    };
    let ours = Ours::read(model).map_err(about)?;
    let is_generic = shelf::is_of_kicad(from.path) || ours.as_ref().is_some_and(|ours| ours.is_generic);
    let (model, name, origin, values, data_sheet) = match ours {
        Some(Ours { model, name, file, values, data_sheet, .. }) => (model, name, file, values, data_sheet),
        None => (model.clone(), model.name.clone(), Some(called.to_owned()), BTreeMap::new(), None),
    };
    let (model, mut values) = with_params(model, values, &params).map_err(about)?;
    if is_passive(model.kind)
        && let Some(size) = part.prefix.chars().next().and_then(|letter| size_of(letter, part.value))
    {
        let size = quantity(size)?;
        model.needs.iter().for_each(|name| _ = values.entry(name.clone()).or_insert(size));
    }
    let is_part = model.kind == ModelKind::Part || part.fields.device == "SUBCKT";
    let others = match is_part {
        _ if from.is_in_order => Others::Open,
        true => Others::ByNumber,
        false => Others::InOrder,
    };
    let model = if is_part { model } else { with_fourth_pin(part, model).map_err(about)? };
    let names = if is_part { pins::own_names(&model.pins) } else { pins::names_of(&model) };
    let text = complete(model, origin, values).map_err(about)?;
    let behavior = match data_sheet {
        Some(values) if is_text_of(&values, &text) => Behavior::DataSheet(values),
        _ if is_generic => Behavior::Generic(text),
        _ => Behavior::File(text),
    };
    let model = shelf.put(&name, behavior)?;
    let field = &part.fields.pins;
    match inside.filter(|_| !field.is_empty()) {
        Some((names, copies)) => {
            let outside = pins::said(field, &names, part.symbol, Others::ByNumber);
            let copies = outside.and_then(|outside| pins::through(copies, &outside)).map_err(about)?;
            Ok(Found::Model { model: model.id, copies })
        }
        None => with_pins(part, model, &names, others, from.is_in_order).map_err(about),
    }
}

/// A transistor whose fourth pin the field names. By itself, a `.model` has it joined to another one.
fn with_fourth_pin(part: &Part<'_>, model: Model) -> Result<Model, String> {
    let (inside, apart, fourth) = match model.kind {
        ModelKind::Npn | ModelKind::Pnp => ("Q1 C B E ", "Q1 C B E S ", " S"),
        ModelKind::Nmos | ModelKind::Pmos => ("M1 D G S S ", "M1 D G S B ", " B"),
        _ => return Ok(model),
    };
    let numbers = pins::numbers(part.symbol);
    let is_fourth = |(number, pin): (&str, &str)| FOURTH_PIN.contains(&pin) && numbers.contains(&number);
    let has_one = model.lines.iter().any(|line| line.starts_with(inside));
    if !has_one || !pins::pairs(&part.fields.pins).any(is_fourth) {
        return Ok(model);
    }
    let changed = |line: &String| match line.strip_prefix(inside) {
        Some(rest) => format!("{apart}{rest}"),
        None if line.starts_with(".subckt ") => format!("{line}{fourth}"),
        None => line.clone(),
    };
    let lines: Vec<String> = model.lines.iter().map(changed).collect();
    let changed = read_again(&model.name, &lines).map_err(|refused| shelf::reason(&refused))?;
    Ok(Model { notes: model.notes, ..changed })
}

fn with_pins(
    part: &Part<'_>,
    model: &SimulationModel,
    names: &Names,
    others: Others,
    in_order: bool,
) -> Result<Found, String> {
    let copies = if !part.fields.pins.is_empty() {
        vec![pins::said(&part.fields.pins, names, part.symbol, others)?]
    } else if in_order {
        vec![pins::in_order(names, part.symbol)?]
    } else {
        pins::by_name(model, part.symbol)?
    };
    Ok(Found::Model { model: model.id, copies })
}

fn complete(model: Model, file: Option<String>, values: BTreeMap<String, Quantity>) -> Result<ModelText, String> {
    if let Some(name) = model.needs.iter().find(|name| !values.contains_key(*name)) {
        return Err(format!("nobody says what `{name}` is"));
    }
    let Model { name: entry, pins, lines, .. } = model;
    Ok(ModelText { file, entry, pins, values, lines })
}

/// With what the field `Sim.Params` says about a model from a file.
fn with_params(
    model: Model,
    mut values: BTreeMap<String, Quantity>,
    params: &Params,
) -> Result<(Model, BTreeMap<String, Quantity>), String> {
    let mut others = Vec::new();
    for (name, text) in &params.values {
        let mut known = model.needs.iter().chain(model.presets.keys());
        let Some(name) = known.find(|known| known.eq_ignore_ascii_case(name)) else {
            others.push(format!("{name}={}", in_spice(text)));
            continue;
        };
        let value = number(text).ok_or_else(|| format!("`{name}={text}` is not a number"))?;
        let usual = model.presets.get(name).and_then(|usual| number(usual));
        if usual == Some(value) {
            values.remove(name);
        } else {
            values.insert(name.clone(), quantity(value)?);
        }
    }
    if others.is_empty() {
        return Ok((model, values));
    }
    if model.kind == ModelKind::Part {
        return Err(format!("it has no value for `{}`", others.join(" ")));
    }
    // KiCad puts them in the place of those in the `.model`.
    let names: BTreeSet<String> = others.iter().filter_map(|pair| name_of(pair)).collect();
    let changed = |line: &String| {
        let Some(line) = line.strip_prefix(".model ") else { return line.clone() };
        let (head, inside) = line.split_once('(').unwrap_or((line, ""));
        let inside = inside.strip_suffix(')').unwrap_or(inside);
        let kept = inside.split(' ').filter(|pair| name_of(pair).is_none_or(|name| !names.contains(&name)));
        let all: Vec<&str> = kept.chain(others.iter().map(String::as_str)).collect();
        format!(".model {head}({})", all.join(" "))
    };
    let lines: Vec<String> = model.lines.iter().map(changed).collect();
    let changed = read_again(&model.name, &lines).map_err(|refused| shelf::reason(&refused))?;
    Ok((Model { notes: model.notes, ..changed }, values))
}

fn name_of(pair: &str) -> Option<String> {
    pair.split_once('=').map(|(name, _)| name.to_lowercase())
}

/// A net that a formula asks for and that the part has no pin for. In KiCad it would be one of the circuit.
fn net_outside(model: &Model) -> Option<String> {
    let line = model.lines.iter().find(|line| !line.starts_with('.'))?.to_lowercase();
    let nets = line.match_indices("v(").filter(|(at, _)| !line[..*at].ends_with(|sign: char| sign.is_alphanumeric()));
    let mut nets = nets.filter_map(|(at, _)| line[at + 2..].split_once(')')).flat_map(|(nets, _)| nets.split(','));
    nets.find(|net| !model.pins.iter().any(|pin| pin.eq_ignore_ascii_case(net))).map(str::to_owned)
}

fn is_passive(kind: ModelKind) -> bool {
    matches!(kind, ModelKind::Resistor | ModelKind::Capacitor | ModelKind::Inductor)
}

fn quantity(value: f64) -> Result<Quantity, String> {
    Quantity::try_from(value).map_err(|reason| format!("a value {reason}"))
}

/// What a model without a file is called, after its part.
fn called(part: &Part<'_>) -> String {
    let device = [&part.fields.device, part.prefix].into_iter().find(|name| !name.is_empty());
    let value = Some(part.value).filter(|value| !value.trim().is_empty() && *value != "~" && !value.contains("${"));
    let name = value.or(device).unwrap_or("model");
    name.chars().map(|sign| if sign.is_control() { ' ' } else { sign }).take(MAX_NAME).collect()
}

/// A name that the simulator does not take for one of its own words.
fn entry(letter: char, value: &str) -> String {
    let usable = |sign: char| if sign.is_ascii_alphanumeric() || "+-.".contains(sign) { sign } else { '_' };
    format!("{letter}_{}", value.chars().map(usable).take(MAX_NAME).collect::<String>())
}
