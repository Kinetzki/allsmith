//! The parts of a file, and what each of them defines.

use std::{borrow::Cow, collections::BTreeSet};

use crate::{
    LeftOut, ModelKind, Refused,
    device::Device,
    element,
    formula::Formula,
    names,
    statement::Statement,
    table::Table,
    trouble::Trouble,
    uses::{Names, Place},
    words::Words,
};

const MAX_CHARS: usize = 100_000;

/// The simulator has room for this many levels, together with the one around the whole model.
const MAX_DEPTH: usize = 9;

/// They matter for one run and say nothing about a part.
const FOR_A_RUN: [&str; 30] = [
    ".ac",
    ".autoconverge",
    ".backanno",
    ".control",
    ".dc",
    ".disto",
    ".end",
    ".four",
    ".loadbias",
    ".mc",
    ".meas",
    ".measure",
    ".net",
    ".noise",
    ".op",
    ".option",
    ".options",
    ".plot",
    ".print",
    ".probe",
    ".probe64",
    ".pz",
    ".save",
    ".savebias",
    ".sens",
    ".step",
    ".temp",
    ".tf",
    ".title",
    ".tran",
];

pub struct Value {
    pub formula: Formula,
    /// Whether the `.subckt` line defines it, so that a call may change it.
    pub is_preset: bool,
    pub statement: usize,
}

pub struct Function {
    pub name: String,
    /// In small letters.
    pub parameters: Vec<String>,
    pub body: Formula,
    pub statement: usize,
}

pub struct Model {
    /// Or the reason why it cannot be used.
    pub device: Result<Device, String>,
    pub statement: usize,
}

pub struct Element<'a> {
    pub statement: usize,
    pub text: Cow<'a, str>,
}

#[derive(Default)]
pub struct Part<'a> {
    pub name: String,
    pub parent: Option<usize>,
    /// Its first statement.
    pub head: usize,
    pub pins: Vec<String>,
    pub nets: Names,
    pub values: Table<Value>,
    pub functions: Table<Function>,
    pub models: Table<Model>,
    pub parts: Table<usize>,
    pub elements: Vec<Element<'a>>,
    /// Statements with the voltages it starts from.
    pub starts: Vec<usize>,
    /// Whether it is only there because the file has a bare `.model`.
    pub is_wrapper: bool,
    pub trouble: Option<Trouble>,
}

pub struct Outline<'a> {
    pub statements: &'a [Statement],
    /// The first one stands for the file itself.
    pub parts: Vec<Part<'a>>,
    pub refused: Vec<Refused>,
    pub left_out: Vec<LeftOut>,
    /// Nets that are the same in the whole circuit.
    pub globals: Names,
    /// The parts that have not ended, the outermost first.
    open: Vec<usize>,
    names: Names,
}

impl<'a> Outline<'a> {
    pub fn of(statements: &'a [Statement]) -> Result<Self, Refused> {
        let mut outline = Self {
            statements,
            parts: vec![Part::default()],
            refused: Vec::new(),
            left_out: Vec::new(),
            globals: Names::default(),
            open: vec![0],
            names: Names::default(),
        };
        for (index, statement) in statements.iter().enumerate() {
            outline.take(index);
            // The first one is the file itself.
            if outline.open.len() - 1 > MAX_DEPTH {
                return Err(Refused::at(None, statement, "too many parts stand inside one another"));
            }
        }
        if let Some(part) = outline.open.get(1).map(|part| &outline.parts[*part]) {
            let name = Some(part.name.as_str()).filter(|name| !name.is_empty());
            return Err(Refused::at(name, &statements[part.head], "it has no .ends"));
        }
        outline.wrap_models();
        Ok(outline)
    }

    fn current(&self) -> usize {
        self.open.last().copied().unwrap_or_default()
    }

    fn take(&mut self, index: usize) {
        let statement = &self.statements[index];
        let taken = if statement.is_encrypted() {
            Err("it is encrypted".to_owned())
        } else if statement.text.len() > MAX_CHARS {
            Err("it is longer than 100,000 characters".to_owned())
        } else {
            self.sort_in(index, statement)
        };
        let Err(reason) = taken else { return };
        let part = self.current();
        if part == 0 {
            self.refused.push(Refused::at(None, statement, &reason));
        } else {
            self.parts[part].trouble.get_or_insert(Trouble { statement: index, reason, part });
        }
    }

    fn sort_in(&mut self, index: usize, statement: &'a Statement) -> Result<(), String> {
        let part = self.current();
        let word = names::key(statement.first_word());
        let mut words = Words::new(&statement.text);
        words.skip(statement.first_word().len());
        match word.as_str() {
            ".subckt" => self.begin_part(index, words),
            ".ends" if part == 0 => return Err("there is no .subckt before it".to_owned()),
            ".ends" => self.end_part(index, words),
            ".param" | ".params" => self.add_values(words, index, false)?,
            ".func" => self.add_function(words, index)?,
            ".model" => self.add_model(words, index)?,
            ".ic" | ".nodeset" if part != 0 => self.parts[part].starts.push(index),
            ".global" if part == 0 => {
                while !words.is_empty() {
                    self.globals.on_line(words.word())?;
                    words.skip_marks();
                }
                self.left_out.push(LeftOut::of(statement.line, &statement.text));
            }
            ".inc" | ".include" | ".lib" | ".endl" => {
                return Err("other files are not read, add the one with the model itself".to_owned());
            }
            word if FOR_A_RUN.contains(&word)
                || part == 0 && !word.starts_with('.')
                || word == ".ic"
                || word == ".nodeset" =>
            {
                self.left_out.push(LeftOut::of(statement.line, &statement.text));
            }
            word if word.starts_with('.') => return Err(format!("`{word}` is not supported")),
            _ => {
                let text = Cow::Borrowed(statement.text.as_str());
                self.parts[part].elements.push(Element { statement: index, text });
            }
        }
        Ok(())
    }

    fn begin_part(&mut self, index: usize, words: Words) {
        let parent = self.current();
        let at = self.parts.len();
        self.parts.push(Part { parent: Some(parent), head: index, ..Part::default() });
        self.open.push(at);
        let read = self.read_head(words, index);
        let part = &mut self.parts[at];
        part.trouble = read.err().map(|reason| Trouble { statement: index, reason, part: at });
        let name = part.name.clone();
        if !name.is_empty() {
            self.parts[parent].parts.insert(name, at);
        }
    }

    /// Its name is often missing and sometimes wrong. Only when it is that of a part around the open one, nobody knows
    /// where the parts of the file end.
    fn end_part(&mut self, index: usize, mut words: Words) {
        let name = words.word();
        let is_it = |part: &usize| !name.is_empty() && self.parts[*part].name.eq_ignore_ascii_case(name);
        let ended = self.open.split_off(self.open.iter().rposition(is_it).unwrap_or(self.open.len() - 1));
        let reason = match ended[..] {
            [_] => words.finish().err(),
            _ => Some(format!("it ends the part {name}, but one inside is still open")),
        };
        for part in ended {
            let trouble = reason.clone().map(|reason| Trouble { statement: index, reason, part });
            let first = self.parts[part].trouble.take();
            self.parts[part].trouble = first.or(trouble);
        }
    }

    fn read_head(&mut self, mut words: Words, index: usize) -> Result<(), String> {
        let at = self.current();
        let part = &mut self.parts[at];
        part.name = names::defined(words.word())?.to_owned();
        loop {
            words.skip_marks();
            if words.is_empty() || words.eat_params() || words.is_at_assignment() {
                break;
            }
            let word = words.word();
            if word.ends_with(':') {
                return Err(format!("`{word}` is not supported"));
            }
            if word == "0" || part.nets.has(&names::unmistakable(word)) {
                return Err(format!("{word} cannot be a pin, or is there twice"));
            }
            part.pins.push(part.nets.on_line(word)?);
        }
        if part.pins.is_empty() {
            return Err("it has no pins".to_owned());
        }
        self.add_values(words, index, true)
    }

    fn add_values(&mut self, mut words: Words, index: usize, is_preset: bool) -> Result<(), String> {
        let part = self.current();
        for (name, formula) in words.assignments()? {
            let name = self.names.in_formula(name)?;
            self.parts[part].values.insert(name, Value { formula, is_preset, statement: index });
        }
        Ok(())
    }

    fn add_function(&mut self, mut words: Words, index: usize) -> Result<(), String> {
        let name = words.word();
        if ["i", "v"].contains(&names::key(name).as_str()) {
            return Err(format!("a function cannot be called {name}"));
        }
        let name = self.names.in_formula(name)?;
        let mut parameters: Vec<String> = Vec::new();
        words.expect('(')?;
        while !words.eat(')') {
            let parameter = names::key(&names::own(names::identifier(words.word())?));
            if parameters.contains(&parameter) {
                return Err(format!("{parameter} is there twice"));
            }
            parameters.push(parameter);
            words.eat(',');
        }
        words.eat('=');
        let body = Formula::read(&mut words)?;
        words.finish()?;
        let part = self.current();
        let function = Function { name: name.clone(), parameters, body, statement: index };
        self.parts[part].functions.insert(name, function);
        Ok(())
    }

    fn add_model(&mut self, mut words: Words, index: usize) -> Result<(), String> {
        let name = names::defined(words.word())?.to_owned();
        let device = Device::read(&mut words);
        if let Ok(device) = &device {
            let line = self.statements[index].line;
            self.left_out.extend(device.left_out.iter().map(|text| LeftOut::of(line, text)));
        }
        let part = self.current();
        self.parts[part].models.insert(name, Model { device, statement: index });
        Ok(())
    }

    /// Makes a part of every bare `.model`, so that everybody else only has to know parts with pins.
    fn wrap_models(&mut self) {
        let file = &self.parts[0];
        let mut wrappers = Vec::new();
        for (name, model) in file.models.iter().filter(|(name, _)| !file.parts.has(name)) {
            match (&file.models.find(name), &model.device) {
                (Err(reason), _) | (_, Err(reason)) => {
                    self.refused.push(Refused::at(Some(name), &self.statements[model.statement], reason));
                }
                (_, Ok(device)) => {
                    let (pins, elements) = wrapping(name, device);
                    let element = |text: String| Element { statement: model.statement, text: text.into() };
                    wrappers.push(Part {
                        name: name.to_owned(),
                        parent: Some(0),
                        head: model.statement,
                        pins,
                        elements: elements.into_iter().map(element).collect(),
                        is_wrapper: true,
                        ..Part::default()
                    });
                }
            }
        }
        self.parts.extend(wrappers);
    }

    /// What a value means in a part. Nothing defines those that have to be given.
    pub fn value(&self, part: usize, name: &str) -> Result<Option<Place>, String> {
        self.climb(part, &names::own(name), |part| &part.values)
    }

    pub fn function(&self, part: usize, name: &str) -> Result<Option<Place>, String> {
        self.climb(part, &names::own(name), |part| &part.functions)
    }

    pub fn model(&self, part: usize, name: &str) -> Result<Option<Place>, String> {
        self.climb(part, name, |part| &part.models)
    }

    pub fn part(&self, part: usize, name: &str) -> Result<Option<usize>, String> {
        let place = self.climb(part, name, |part| &part.parts)?;
        Ok(place.map(|(part, index)| *self.parts[part].parts.get(index).1))
    }

    fn climb<T>(
        &self,
        part: usize,
        name: &str,
        table: impl for<'p> Fn(&'p Part<'a>) -> &'p Table<T>,
    ) -> Result<Option<Place>, String> {
        let mut next = Some(part);
        while let Some(part) = next {
            if let Some(index) = table(&self.parts[part]).find(name)? {
                return Ok(Some((part, index)));
            }
            next = self.parts[part].parent;
        }
        Ok(None)
    }

    pub fn value_at(&self, (part, index): Place) -> (&str, &Value) {
        self.parts[part].values.get(index)
    }

    pub fn function_at(&self, (part, index): Place) -> &Function {
        self.parts[part].functions.get(index).1
    }

    pub fn model_at(&self, (part, index): Place) -> (&str, &Model) {
        self.parts[part].models.get(index)
    }

    /// Those that can be used from outside, in the order of the file.
    pub fn models(&self) -> Vec<usize> {
        let is_outermost = |at: &usize| self.parts[*at].parent == Some(0);
        let mut models: Vec<usize> = (0..self.parts.len()).filter(is_outermost).collect();
        models.sort_by_key(|at| self.parts[*at].head);
        models
    }

    /// The models that other ones of the file use. Those that cannot be read count as well, because what they need is
    /// not meant to be used alone.
    pub fn used_by_others(&self) -> BTreeSet<usize> {
        let (mut parts, mut models) = (BTreeSet::new(), BTreeSet::new());
        let users = self.parts.iter().enumerate().filter(|(_, part)| !part.is_wrapper);
        for (at, element) in users.flat_map(|(at, part)| part.elements.iter().map(move |element| (at, element))) {
            match element::called(&element.text) {
                Some(name) => parts.extend(self.part(at, name).ok().flatten().filter(|called| *called != at)),
                None => {
                    let words = element.text.split_whitespace();
                    let places = words.filter_map(|word| self.model(at, word).ok().flatten());
                    models
                        .extend(places.filter(|(part, _)| *part == 0).map(|place| names::key(self.model_at(place).0)));
                }
            }
        }
        let wrappers = self.parts.iter().enumerate().filter(|(_, part)| part.is_wrapper);
        parts.extend(wrappers.filter(|(_, part)| models.contains(&names::key(&part.name))).map(|(at, _)| at));
        parts
    }

    /// One of the whole part.
    pub fn trouble(&self, part: usize, reason: String) -> Trouble {
        Trouble { statement: self.parts[part].head, reason, part }
    }

    pub fn function_places(&self) -> impl Iterator<Item = Place> {
        self.parts.iter().enumerate().flat_map(|(part, each)| (0..each.functions.len()).map(move |index| (part, index)))
    }
}

/// The pins and elements of a part that is nothing but a `.model`.
pub fn wrapping(name: &str, device: &Device) -> (Vec<String>, Vec<String>) {
    let (pins, elements): (&[&str], _) = match device.kind {
        ModelKind::Diode => (&["A", "K"], vec![format!("D1 A K {name}")]),
        ModelKind::Npn | ModelKind::Pnp => (&["C", "B", "E"], vec![format!("Q1 C B E {name}")]),
        ModelKind::Nmos | ModelKind::Pmos if device.is_vdmos() => (&["D", "G", "S"], vec![format!("M1 D G S {name}")]),
        ModelKind::Nmos | ModelKind::Pmos => (&["D", "G", "S"], vec![format!("M1 D G S S {name}")]),
        ModelKind::Njf | ModelKind::Pjf => (&["D", "G", "S"], vec![format!("J1 D G S {name}")]),
        ModelKind::Resistor => (&["1", "2"], vec![format!("R1 1 2 {name} {{value}}")]),
        ModelKind::Capacitor => (&["1", "2"], vec![format!("C1 1 2 {name} {{value}}")]),
        ModelKind::Inductor => (&["1", "2"], vec![format!("L1 1 2 {name} {{value}}")]),
        ModelKind::Switch => (&["1", "2", "C+", "C-"], vec![format!("S1 1 2 C+ C- {name}")]),
        ModelKind::CurrentSwitch => {
            (&["1", "2", "C+", "C-"], vec!["V1 C+ C- 0".to_owned(), format!("W1 1 2 V1 {name}")])
        }
        ModelKind::Part => (&[], Vec::new()),
    };
    (pins.iter().map(|pin| (*pin).to_owned()).collect(), elements)
}
