//! Puts each part together with everything that it needs.

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use crate::{
    ModelKind,
    bodies::Functions,
    element, names,
    order::in_order,
    outline::{Outline, Part, wrapping},
    room::{NAME_BYTES, Room},
    spelling::{Speller, View},
    trouble::{Problem, Trouble},
    uses::{Names, Place, Uses, Values},
    words::Words,
};

/// How many values, functions, models and parts a part may take from elsewhere. One counts each time it comes along.
const MAX_TAKEN: usize = 10_000;

/// Of the text of a model, so that it can be read again.
const MAX_BYTES: usize = 2 * 1024 * 1024;

pub struct Written {
    /// From its `.subckt` to its `.ends`.
    pub lines: Vec<String>,
    /// Of the lines.
    bytes: usize,
    pub presets: BTreeMap<String, String>,
    pub kind: ModelKind,
    /// Values that it takes from where it is used.
    outer: Values,
    /// The parts that it uses, also through others.
    parts: BTreeSet<usize>,
}

impl Written {
    /// Values that nothing in the file defines.
    pub fn needs(&self) -> Vec<String> {
        self.outer.iter().map(|(name, _)| name.to_owned()).collect()
    }
}

pub struct Parts<'a> {
    outline: &'a Outline<'a>,
    functions: &'a Functions<'a>,
    room: &'a Room,
    written: BTreeMap<usize, Result<Written, Trouble>>,
}

impl<'a> Parts<'a> {
    pub fn of(outline: &'a Outline<'a>, functions: &'a Functions<'a>, room: &'a Room) -> Self {
        let called = |at: usize| {
            let names = outline.parts[at].elements.iter().filter_map(|element| element::called(&element.text));
            names.filter_map(|name| outline.part(at, name).ok().flatten()).collect()
        };
        let order = in_order(1..outline.parts.len(), called);
        let mut parts = Self { outline, functions, room, written: BTreeMap::new() };
        for at in order.sorted {
            let written = match order.circles.get(&at) {
                Some(circle) => {
                    let names: Vec<&str> = circle.iter().map(|part| &*outline.parts[*part].name).collect();
                    let reason = format!("it contains itself: {}", names.join(" → "));
                    Err(Trouble { statement: outline.parts[at].head, reason, part: at })
                }
                None => Writer::new(&parts, at).write(),
            };
            parts.written.insert(at, written);
        }
        parts
    }

    pub fn written(&self, at: usize) -> Result<&Written, Trouble> {
        match self.written.get(&at) {
            Some(written) => written.as_ref().map_err(Clone::clone),
            None => Err(Trouble {
                statement: self.outline.parts[at].head,
                reason: "it contains itself".to_owned(),
                part: at,
            }),
        }
    }

    /// The text of a model: the part, and behind it all that it uses.
    pub fn text(&self, at: usize) -> Result<Vec<String>, Trouble> {
        let written = self.written(at)?;
        let trouble = |reason| self.outline.trouble(at, reason);
        let mut known = BTreeSet::from([names::key(&self.outline.parts[at].name)]);
        let mut all = vec![written];
        for part in &written.parts {
            let Part { name, parent, .. } = &self.outline.parts[*part];
            if !known.insert(names::key(name)) {
                return Err(trouble(format!("it uses two different parts with the name {name}")));
            }
            if *parent == Some(0) {
                all.push(self.written(*part)?);
            }
        }
        let bytes = all.iter().map(|written| written.bytes).sum();
        if bytes > MAX_BYTES {
            return Err(trouble("with all that it uses it is larger than 2 MB".to_owned()));
        }
        self.room.take(bytes).map_err(trouble)?;
        Ok(all.iter().flat_map(|written| &written.lines).cloned().collect())
    }
}

/// What a part has to have in its own text, in the order in which it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Definition {
    Value(Place),
    Function(Place),
    Model(Place),
}

struct Copied {
    line: String,
    needs: Vec<Definition>,
}

/// The simulator looks a name up where a function, a model or a part is used. In a file it means what it does where
/// they are defined. So each part gets a copy of all that it uses, and is refused when a name would change its meaning.
struct Writer<'a> {
    parts: &'a Parts<'a>,
    outline: &'a Outline<'a>,
    at: usize,
    /// The names of all of them.
    elements: Names,
    nets: Names,
    values: Values,
    copied: BTreeMap<Definition, Copied>,
    /// The parts that it calls itself.
    called: BTreeSet<usize>,
    used: BTreeSet<usize>,
    /// How much of it comes from elsewhere.
    taken: usize,
    /// Of its text until now.
    bytes: usize,
}

impl<'a> Writer<'a> {
    fn new(parts: &'a Parts<'a>, at: usize) -> Self {
        Self {
            parts,
            outline: parts.outline,
            at,
            elements: Names::default(),
            nets: Names::default(),
            values: Values::default(),
            copied: BTreeMap::new(),
            called: BTreeSet::new(),
            used: BTreeSet::new(),
            taken: 0,
            bytes: 0,
        }
    }

    fn view(&self, part: usize) -> View<'a> {
        View { outline: self.outline, functions: self.parts.functions, part }
    }

    fn trouble(&self, statement: usize, problem: impl Into<Problem>) -> Trouble {
        problem.into().at(statement, self.at)
    }

    fn write(mut self) -> Result<Written, Trouble> {
        let part = &self.outline.parts[self.at];
        if let Some(trouble) = &part.trouble {
            return Err(trouble.clone());
        }
        if let Some(parent) = part.parent {
            let twin = self.outline.parts[parent].parts.find(&part.name);
            twin.map_err(|reason| self.trouble(part.head, reason))?;
        }
        self.nets = part.nets.clone();
        for element in &part.elements {
            let name = Words::new(&element.text).word();
            let is_there = self.elements.has(&names::unmistakable(name));
            let added =
                if is_there { Err(format!("there are two elements {name}")) } else { self.elements.on_line(name) };
            added.map_err(|reason| self.trouble(element.statement, reason))?;
        }
        let (head, presets) = self.head()?;
        self.make_room(head.len()).map_err(|reason| self.trouble(part.head, reason))?;
        let mut elements = Vec::new();
        for element in &part.elements {
            let line = element::read(self.view(self.at), &self.elements, &element.text);
            elements.push(self.keep(line, element.statement)?);
        }
        for start in &part.starts {
            let line = element::read_start(self.view(self.at), &self.outline.statements[*start].text);
            elements.push(self.keep(line, *start)?);
        }
        self.check_nets()?;
        let mut lines = vec![head];
        lines.extend(self.values_in_order()?);
        lines.extend(self.lines_of(|definition| matches!(definition, Definition::Function(_))));
        lines.extend(elements);
        // The simulator only knows the switches of PSpice when their models stand before the parts inside.
        lines.extend(self.lines_of(|definition| matches!(definition, Definition::Model(_))));
        let (outline, at, used) = (self.outline, self.at, mem::take(&mut self.used));
        for inner in used.iter().filter(|inner| outline.parts[**inner].parent == Some(at)) {
            let inner = self.parts.written(*inner)?;
            self.make_room(inner.bytes).map_err(|reason| self.trouble(part.head, reason))?;
            lines.extend_from_slice(&inner.lines);
        }
        lines.push(format!(".ends {}", part.name));
        let bytes = lines.iter().map(|line| line.len() + 1).sum();
        let outer = self.values.iter().filter(|(_, place)| self.is_outer(*place));
        let outer = outer.map(|(name, place)| (name.to_owned(), place)).collect();
        Ok(Written { lines, bytes, presets, kind: self.kind(), outer, parts: used })
    }

    fn make_room(&mut self, bytes: usize) -> Result<(), String> {
        self.parts.room.take(bytes + NAME_BYTES)?;
        self.bytes += bytes + 1;
        if self.bytes > MAX_BYTES { Err("it becomes larger than 2 MB".to_owned()) } else { Ok(()) }
    }

    /// The `.subckt` line, and the values that it declares.
    fn head(&mut self) -> Result<(String, BTreeMap<String, String>), Trouble> {
        let part = &self.outline.parts[self.at];
        let mut line = format!(".subckt {} {}", part.name, part.pins.join(" "));
        let mut presets = BTreeMap::new();
        for (name, value) in part.values.iter().filter(|(_, value)| value.is_preset) {
            part.values.find(name).map_err(|reason| self.trouble(part.head, reason))?;
            let mut speller = Speller::of_values(self.view(self.at));
            let text = speller.value(&value.formula).map_err(|problem| self.trouble(part.head, problem))?;
            let Speller { uses, .. } = speller;
            if !uses.functions.is_empty() || uses.values.iter().any(|(_, place)| place.is_some()) {
                let reason = format!("the preset of {name} depends on other values, which is not supported");
                return Err(self.trouble(part.head, reason));
            }
            line = format!("{line} {name}={text}");
            presets.insert(name.to_owned(), text);
            self.take(uses, part.head)?;
        }
        Ok((line, presets))
    }

    fn keep(&mut self, line: Result<element::Line, Problem>, statement: usize) -> Result<String, Trouble> {
        let element::Line { text, uses } = line.map_err(|problem| self.trouble(statement, problem))?;
        self.make_room(text.len()).map_err(|reason| self.trouble(statement, reason))?;
        self.take(uses, statement)?;
        Ok(text)
    }

    /// Takes over what a statement uses, and what that needs in turn.
    fn take(&mut self, uses: Uses, statement: usize) -> Result<(), Trouble> {
        let mut waiting = vec![(uses, String::new())];
        while let Some((uses, origin)) = waiting.pop() {
            self.check_meaning(&uses, &origin).map_err(|reason| self.trouble(statement, reason))?;
            let Uses { values, functions, models, parts, nets, .. } = uses;
            self.nets.extend(nets).map_err(|reason| self.trouble(statement, reason))?;
            for (name, place) in values.iter() {
                if self.values.insert(name.to_owned(), place) {
                    waiting.extend(self.take_value(place)?);
                }
            }
            for place in functions {
                if !self.copied.contains_key(&Definition::Function(place)) {
                    waiting.push(self.take_function(place)?);
                }
            }
            for place in models {
                if !self.copied.contains_key(&Definition::Model(place)) {
                    waiting.push(self.take_model(place)?);
                }
            }
            for part in parts {
                if self.called.insert(part) {
                    waiting.push(self.take_part(part)?);
                }
            }
            if self.taken > MAX_TAKEN {
                return Err(self.trouble(statement, format!("it uses more than {MAX_TAKEN} things from elsewhere")));
            }
        }
        Ok(())
    }

    /// Names were looked up where they stand, but the simulator finds what they mean here.
    fn check_meaning(&self, uses: &Uses, origin: &str) -> Result<(), String> {
        let other = |name: &str| format!("{name} has another meaning in {origin}");
        for (name, place) in uses.values.iter() {
            if self.outline.value(self.at, name)? != place {
                return Err(other(name));
            }
        }
        for place in &uses.functions {
            let name = &self.outline.function_at(*place).name;
            if self.outline.function(self.at, name)? != Some(*place) {
                return Err(other(name));
            }
        }
        match uses.currents.iter().find(|element| !self.elements.has(element)) {
            Some(element) => Err(format!("there is no element {element} in the part")),
            None => Ok(()),
        }
    }

    /// Whether whoever uses the part has to define the value. One of a part around this one stays there, because its
    /// users can change it.
    fn is_outer(&self, place: Option<Place>) -> bool {
        place.is_none_or(|(part, _)| part != 0 && part != self.at)
    }

    fn take_value(&mut self, place: Option<Place>) -> Result<Option<(Uses, String)>, Trouble> {
        let Some(place) = place.filter(|place| !self.is_outer(Some(*place))) else {
            self.taken += 1;
            return Ok(None);
        };
        let (name, value) = self.outline.value_at(place);
        if value.is_preset {
            return Ok(None);
        }
        let mut speller = Speller::of_values(self.view(place.0));
        let trouble = |problem: Problem| problem.at(value.statement, place.0);
        let text = speller.value(&value.formula).map_err(trouble)?;
        self.copy(Definition::Value(place), format!(".param {name}={text}"), &speller.uses).map_err(trouble)?;
        Ok(Some((speller.uses, format!("the value {name}"))))
    }

    fn take_function(&mut self, place: Place) -> Result<(Uses, String), Trouble> {
        let function = self.outline.function_at(place);
        let trouble = |problem: Problem| problem.at(function.statement, place.0);
        let body = self.parts.functions.body(place).map_err(trouble)?;
        self.copy(Definition::Function(place), body.text.clone(), &body.uses).map_err(trouble)?;
        Ok((body.uses.clone(), format!("the function {}", function.name)))
    }

    fn take_model(&mut self, place: Place) -> Result<(Uses, String), Trouble> {
        let (name, model) = self.outline.model_at(place);
        let trouble = |problem: Problem| problem.at(model.statement, place.0);
        let device = model.device.as_ref().map_err(|reason| trouble(reason.clone().into()))?;
        let mut speller = Speller::of_values(self.view(place.0));
        let line = device.write(name, &mut speller).map_err(trouble)?;
        self.copy(Definition::Model(place), line, &speller.uses).map_err(trouble)?;
        Ok((speller.uses, format!("the model {name}")))
    }

    fn take_part(&mut self, part: usize) -> Result<(Uses, String), Trouble> {
        let written = self.parts.written(part)?;
        let names = 1 + written.parts.len() + written.outer.len();
        self.parts.room.take(names * NAME_BYTES).map_err(|reason| self.outline.trouble(self.at, reason))?;
        self.used.insert(part);
        self.used.extend(&written.parts);
        self.taken += names;
        let uses = Uses { values: written.outer.clone(), ..Uses::default() };
        Ok((uses, format!("the part {}", self.outline.parts[part].name)))
    }

    fn copy(&mut self, definition: Definition, line: String, uses: &Uses) -> Result<(), Problem> {
        self.make_room(line.len())?;
        let (Definition::Value(place) | Definition::Function(place) | Definition::Model(place)) = definition;
        if place.0 != self.at {
            self.taken += 1;
        }
        let values = uses.values.iter().filter_map(|(_, place)| place).map(Definition::Value);
        let functions = uses.functions.iter().copied().map(Definition::Function);
        self.copied.insert(definition, Copied { line, needs: values.chain(functions).collect() });
        Ok(())
    }

    fn lines_of(&self, is_wanted: impl Fn(&Definition) -> bool) -> impl Iterator<Item = String> {
        self.copied.iter().filter(move |(definition, _)| is_wanted(definition)).map(|(_, copied)| copied.line.clone())
    }

    fn values_in_order(&self) -> Result<Vec<String>, Trouble> {
        let needed = |definition: Definition| match self.copied.get(&definition) {
            Some(copied) => copied.needs.clone(),
            None => Vec::new(),
        };
        let order = in_order(self.copied.keys().copied(), needed);
        if let Some((definition, circle)) = order.circles.first_key_value() {
            let names: Vec<&str> = circle.iter().map(|definition| self.name_of(*definition)).collect();
            let statement = self.statement_of(*definition);
            return Err(self.trouble(statement, format!("a value depends on itself: {}", names.join(" → "))));
        }
        let values = order.sorted.iter().filter(|definition| matches!(definition, Definition::Value(_)));
        Ok(values.filter_map(|definition| self.copied.get(definition)).map(|copied| copied.line.clone()).collect())
    }

    fn name_of(&self, definition: Definition) -> &'a str {
        match definition {
            Definition::Value(place) => self.outline.value_at(place).0,
            Definition::Function(place) => &self.outline.function_at(place).name,
            Definition::Model(place) => self.outline.model_at(place).0,
        }
    }

    fn statement_of(&self, definition: Definition) -> usize {
        match definition {
            Definition::Value(place) => self.outline.value_at(place).1.statement,
            Definition::Function(place) => self.outline.function_at(place).statement,
            Definition::Model(place) => self.outline.model_at(place).1.statement,
        }
    }

    /// A net that is the same in the whole circuit would only be one of this part.
    fn check_nets(&self) -> Result<(), Trouble> {
        let part = &self.outline.parts[self.at];
        let is_global = |net: &&str| net.starts_with("$g_") || self.outline.globals.has(net);
        match self.nets.iter().find(|net| is_global(net) && !part.nets.has(net)) {
            Some(net) => {
                let reason = format!("its net {net} is the same in the whole circuit, which is not supported");
                Err(self.trouble(part.head, reason))
            }
            None => Ok(()),
        }
    }

    /// That of its only model, if it looks as the reader itself would write it.
    fn kind(&self) -> ModelKind {
        let part = &self.outline.parts[self.at];
        let Ok(Some(place)) = self.outline.model(self.at, &part.name) else { return ModelKind::Part };
        let (name, model) = self.outline.model_at(place);
        let Ok(device) = &model.device else { return ModelKind::Part };
        let (pins, elements) = wrapping(name, device);
        let ours = part.pins.iter().map(String::as_str).chain(part.elements.iter().map(|element| &*element.text));
        let expected = pins.iter().chain(&elements).map(String::as_str);
        let is_wrapped = part.starts.is_empty() && ours.map(names::key).eq(expected.map(names::key));
        if is_wrapped { device.kind } else { ModelKind::Part }
    }
}
