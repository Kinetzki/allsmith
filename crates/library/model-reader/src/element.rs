//! Reads the line of an element and writes it anew.

use std::{collections::BTreeSet, mem};

use crate::{
    ModelKind,
    formula::Formula,
    names,
    spelling::{Speller, View},
    trouble::Problem,
    uses::{Names, Place, Uses},
    words::Words,
};

const MAX_INPUTS: usize = 100;

/// Shapes of a source, with how many values each takes at most. The simulator has more, some of which read files.
const SHAPES: [(&str, &str, usize); 5] =
    [("PULSE", "PULSE", 7), ("SIN", "SIN", 6), ("SINE", "SIN", 6), ("EXP", "EXP", 6), ("PWL", "PWL", usize::MAX)];

pub struct Line {
    pub text: String,
    pub uses: Uses,
}

/// `elements` are the names of all in the same part.
pub fn read(view: View, elements: &Names, text: &str) -> Result<Line, Problem> {
    let mut words = Words::new(text);
    let name = names::unmistakable(names::checked(words.word())?);
    let letter = name.chars().next().map_or(' ', |letter| letter.to_ascii_uppercase());
    let mut reader = Reader { view, elements, words, uses: Uses::default(), out: vec![name], model: None };
    match letter {
        'R' | 'C' | 'L' => reader.passive(letter)?,
        'D' => {
            reader.nets(2)?;
            reader.model_and_size(&[ModelKind::Diode])?;
        }
        'J' => {
            reader.nets(3)?;
            reader.model_and_size(&[ModelKind::Njf, ModelKind::Pjf])?;
        }
        'Q' => {
            reader.nets(3)?;
            reader.fourth_net()?;
            reader.model_and_size(&[ModelKind::Npn, ModelKind::Pnp])?;
        }
        'M' => reader.mos_transistor()?,
        'E' | 'G' => reader.controlled_by_nets()?,
        'F' | 'H' => reader.controlled_by_current()?,
        'B' => reader.behaviour()?,
        'V' | 'I' => reader.source()?,
        'S' => {
            reader.nets(4)?;
            reader.switch(ModelKind::Switch)?;
        }
        'W' => {
            reader.nets(2)?;
            reader.meter()?;
            reader.switch(ModelKind::CurrentSwitch)?;
        }
        'K' => reader.coupling()?,
        'T' => {
            reader.nets(4)?;
            reader.settings(&["f", "nl", "td", "z0"])?;
        }
        'X' => reader.call()?,
        'U' => return Err("digital parts are not supported".into()),
        'A' => return Err("parts that are made of program code are not supported".into()),
        _ => return Err(format!("elements with the letter {letter} are not supported").into()),
    }
    reader.words.finish()?;
    Ok(Line { text: reader.out.join(" "), uses: reader.uses })
}

/// A statement with voltages to start from, `.ic` or `.nodeset` (A350).
pub fn read_start(view: View, text: &str) -> Result<Line, Problem> {
    let mut words = Words::new(text);
    let out = vec![names::key(words.word())];
    let mut reader = Reader { view, elements: &Names::default(), words, uses: Uses::default(), out, model: None };
    while !reader.words.is_empty() {
        let quantity = reader.words.word();
        if !quantity.eq_ignore_ascii_case("v") {
            return Err(format!("`{quantity}` cannot be set here, only the voltage of a net").into());
        }
        reader.words.expect('(')?;
        let net = reader.view.net(reader.words.word());
        let net = reader.uses.nets.on_line(net)?;
        reader.words.expect(')')?;
        reader.words.eat('=');
        let value = reader.next_value()?;
        reader.out.push(format!("V({net})={value}"));
        reader.words.skip_marks();
    }
    if reader.out.len() < 2 {
        return Err("it names no net".into());
    }
    Ok(Line { text: reader.out.join(" "), uses: reader.uses })
}

/// The name of the part that a line calls, also when the rest of it cannot be read.
pub fn called(text: &str) -> Option<&str> {
    let mut words = Words::new(text);
    if words.word().starts_with(['X', 'x']) { call_words(&mut words).pop() } else { None }
}

/// The nets and the part, up to the values that are given.
fn call_words<'a>(words: &mut Words<'a>) -> Vec<&'a str> {
    let mut found = Vec::new();
    loop {
        words.skip_marks();
        let is_at_end = words.next_word().is_empty() || words.eat_params() || words.is_at_assignment();
        if is_at_end {
            return found;
        }
        found.push(words.word());
    }
}

struct Reader<'a> {
    view: View<'a>,
    elements: &'a Names,
    words: Words<'a>,
    uses: Uses,
    out: Vec<String>,
    model: Option<Place>,
}

impl Reader<'_> {
    fn nets(&mut self, count: usize) -> Result<(), Problem> {
        for _ in 0..count {
            self.words.skip_marks();
            let net = self.words.word();
            self.net(net)?;
        }
        self.words.skip_marks();
        Ok(())
    }

    fn net(&mut self, word: &str) -> Result<(), Problem> {
        self.out.push(self.uses.nets.on_line(self.view.net(word))?);
        Ok(())
    }

    /// What has to be known before the simulation begins.
    fn value(&mut self, formula: &Formula) -> Result<String, Problem> {
        let mut speller = Speller::of_values(self.view);
        let text = speller.value(formula)?;
        self.uses.extend(speller.uses)?;
        Ok(text)
    }

    fn next_value(&mut self) -> Result<String, Problem> {
        let value = self.words.value()?;
        self.value(&value)
    }

    /// All values up to the end, in whatever brackets.
    fn values_to_the_end(&mut self) -> Result<Vec<Formula>, Problem> {
        let mut values = Vec::new();
        loop {
            self.words.skip_marks();
            if self.words.is_empty() {
                return Ok(values);
            }
            values.push(self.words.value()?);
        }
    }

    /// What may follow the nets.
    fn formula(&mut self, formula: &Formula) -> Result<String, Problem> {
        let mut speller = Speller::of_nets(self.view);
        let text = speller.text(formula)?;
        self.uses.extend(speller.uses)?;
        Ok(format!("{{{text}}}"))
    }

    fn settings(&mut self, known: &[&str]) -> Result<(), Problem> {
        for (name, value) in self.words.assignments()? {
            let name = names::key(name);
            if !known.contains(&name.as_str()) {
                return Err(not_supported(&name));
            }
            let value = self.value(&value)?;
            self.out.push(format!("{name}={value}"));
        }
        Ok(())
    }

    fn model(&mut self, kinds: &[ModelKind], word: &str) -> Result<(), Problem> {
        let name = names::checked(word)?;
        let Some(place) = self.view.outline.model(self.view.part, name)? else {
            return Err(format!("the model {name} is not in the file").into());
        };
        // One that cannot be read says so itself.
        if let Ok(device) = &self.view.outline.model_at(place).1.device
            && !kinds.contains(&device.kind)
        {
            return Err(format!("the model {name} is that of a {}", device.kind).into());
        }
        self.uses.models.insert(place);
        self.model = Some(place);
        self.out.push(name.to_owned());
        Ok(())
    }

    fn model_and_size(&mut self, kinds: &[ModelKind]) -> Result<(), Problem> {
        let word = self.words.word();
        self.model(kinds, word)?;
        if self.words.is_at_value() {
            let area = self.next_value()?;
            self.out.push(area);
        }
        self.settings(&["area", "m"])
    }

    /// Takes the next word for a net when the model stands only behind it.
    fn fourth_net(&mut self) -> Result<(), Problem> {
        let is_model = |word: &str| Ok::<_, String>(self.view.outline.model(self.view.part, word)?.is_some());
        let mut behind = self.words.clone();
        let word = behind.word();
        let next = behind.next_word();
        let is_last = next.is_empty() || behind.is_at_assignment() || Formula::from_number(next).is_ok();
        if !is_model(next)? && (is_last || is_model(word)?) {
            return Ok(());
        }
        self.words = behind;
        // PSpice's way to say that this is a net and no model.
        self.net(word.strip_prefix('[').and_then(|net| net.strip_suffix(']')).unwrap_or(word))
    }

    fn mos_transistor(&mut self) -> Result<(), Problem> {
        self.nets(3)?;
        self.fourth_net()?;
        let nets = self.out.len() - 1;
        let word = self.words.word();
        self.model(&[ModelKind::Nmos, ModelKind::Pmos], word)?;
        let device = self.model.and_then(|place| self.view.outline.model_at(place).1.device.as_ref().ok());
        let expected = if device.is_some_and(|device| device.is_vdmos()) { 3 } else { 4 };
        if nets != expected {
            return Err(format!("a transistor of this kind has {expected} nets and not {nets}").into());
        }
        self.settings(&["ad", "as", "l", "m", "nrd", "nrs", "pd", "ps", "w"])
    }

    /// `R1 a b [model] value [TC=a,b]`. One that follows the nets is written as `R={…}`.
    fn passive(&mut self, letter: char) -> Result<(), Problem> {
        self.nets(2)?;
        let (mut model, mut value, mut settings) = (None, None, Vec::new());
        while !self.words.is_empty() {
            let mut given = None;
            if self.words.is_at_value() {
                given = Some(self.words.value()?);
            } else if self.words.is_at_assignment() {
                let name = names::key(self.words.word());
                self.words.eat('=');
                match name.as_str() {
                    "tc" => {
                        settings.push(("tc1", self.words.value()?));
                        self.words.eat(',');
                        if self.words.is_at_value() {
                            settings.push(("tc2", self.words.value()?));
                        }
                    }
                    "tc1" => settings.push(("tc1", Formula::read(&mut self.words)?)),
                    "tc2" => settings.push(("tc2", Formula::read(&mut self.words)?)),
                    "m" => settings.push(("m", Formula::read(&mut self.words)?)),
                    "ic" if letter != 'R' => settings.push(("ic", Formula::read(&mut self.words)?)),
                    name if name == "value" || name.eq_ignore_ascii_case(letter.encode_utf8(&mut [0; 4])) => {
                        given = Some(Formula::read(&mut self.words)?);
                    }
                    name => return Err(not_supported(name)),
                }
            } else if model.replace(names::checked(self.words.word())?).is_some() {
                return Err("it names two models".into());
            }
            if given.is_some() && mem::replace(&mut value, given).is_some() {
                return Err("it has two values".into());
            }
        }
        if let Some(name) = model {
            let kind = match letter {
                'R' => ModelKind::Resistor,
                'C' => ModelKind::Capacitor,
                _ => ModelKind::Inductor,
            };
            self.model(&[kind], name)?;
        }
        let value = value.ok_or("its value is missing")?;
        let mut trial = Speller::of_nets(self.view);
        trial.text(&value)?;
        let text = if trial.uses.needs_nets {
            if model.is_some() || settings.iter().any(|(name, _)| !name.starts_with("tc")) {
                return Err("a value that follows the nets cannot have a model, `M=` or `IC=`".into());
            }
            format!("{letter}={}", self.formula(&value)?)
        } else {
            self.value(&value)?
        };
        self.out.push(text);
        for (name, value) in settings {
            let value = self.value(&value)?;
            self.out.push(format!("{name}={value}"));
        }
        Ok(())
    }

    fn controlled_by_nets(&mut self) -> Result<(), Problem> {
        self.nets(2)?;
        if self.words.eat_word("value") {
            self.words.eat('=');
            let formula = Formula::read(&mut self.words)?;
            let formula = self.formula(&formula)?;
            self.out.push(format!("VALUE={formula}"));
            return Ok(());
        }
        if self.words.eat_word("table") {
            return self.table();
        }
        if self.words.eat_word("poly") {
            return self.polynomial(|reader| reader.nets(2));
        }
        let word = self.words.next_word();
        if ["laplace", "freq", "chebyshev"].contains(&names::key(word).as_str()) {
            return Err(format!("{} is not supported", word.to_ascii_uppercase()).into());
        }
        self.nets(2)?;
        let gain = self.next_value()?;
        self.out.push(gain);
        Ok(())
    }

    fn table(&mut self) -> Result<(), Problem> {
        self.words.eat('=');
        let input = Formula::read(&mut self.words)?;
        self.words.eat('=');
        let points = self.values_to_the_end()?;
        let mut speller = Speller::of_nets(self.view);
        let table = speller.table(&input, &points)?;
        self.uses.extend(speller.uses)?;
        self.out.push(format!("VALUE={{{table}}}"));
        Ok(())
    }

    fn polynomial(&mut self, input: impl Fn(&mut Self) -> Result<(), Problem>) -> Result<(), Problem> {
        self.words.skip_marks();
        let count = self.words.word().parse().ok().filter(|count| (1..=MAX_INPUTS).contains(count));
        let count = count.ok_or("the number of its inputs is missing behind POLY")?;
        self.out.push(format!("POLY({count})"));
        for _ in 0..count {
            input(self)?;
        }
        let factors = self.values_to_the_end()?;
        if factors.is_empty() {
            return Err("the factors of POLY are missing".into());
        }
        // A single one belongs to the input and is no constant.
        if count == 1 && factors.len() == 1 {
            self.out.push("0".to_owned());
        }
        for factor in &factors {
            let factor = self.value(factor)?;
            self.out.push(factor);
        }
        Ok(())
    }

    fn controlled_by_current(&mut self) -> Result<(), Problem> {
        self.nets(2)?;
        if self.words.eat_word("poly") {
            return self.polynomial(Self::meter);
        }
        self.meter()?;
        let gain = self.next_value()?;
        self.out.push(gain);
        Ok(())
    }

    /// The voltage source whose current is used.
    fn meter(&mut self) -> Result<(), Problem> {
        self.element('V')
    }

    fn element(&mut self, letter: char) -> Result<(), Problem> {
        self.words.skip_marks();
        let word = names::checked(self.words.word())?;
        let name = names::unmistakable(word);
        if !name.to_ascii_uppercase().starts_with(letter) || !self.elements.has(&name) {
            return Err(format!("there is no element {word} with the letter {letter} in the part").into());
        }
        self.out.push(name);
        self.words.skip_marks();
        Ok(())
    }

    fn behaviour(&mut self) -> Result<(), Problem> {
        self.nets(2)?;
        let quantity = self.words.word().to_ascii_uppercase();
        if quantity != "V" && quantity != "I" {
            return Err("it needs `V=` or `I=`".into());
        }
        self.words.expect('=')?;
        let formula = Formula::read(&mut self.words)?;
        let formula = self.formula(&formula)?;
        self.out.push(format!("{quantity}={formula}"));
        Ok(())
    }

    fn source(&mut self) -> Result<(), Problem> {
        self.nets(2)?;
        let (mut level, mut shape) = (None, None);
        while !self.words.is_empty() {
            let word = self.words.next_word();
            let last = if self.words.eat_word("ac") {
                self.skip_small_signal()?;
                None
            } else if let Some((_, name, most)) = SHAPES.into_iter().find(|(name, ..)| name.eq_ignore_ascii_case(word))
            {
                self.words.skip(word.len());
                shape.replace(self.shape(name, most)?)
            } else {
                if self.words.eat_word("dc") {
                    self.words.eat('=');
                }
                let word = self.words.next_word();
                if self.words.rest()[word.len()..].trim_start().starts_with(['(', '=']) {
                    return Err(format!("`{word}` is not supported for a source").into());
                }
                level.replace(self.next_value()?)
            };
            if last.is_some() {
                return Err("it has two values of one kind".into());
            }
        }
        if level.is_none() && shape.is_none() {
            level = Some("0".to_owned());
        }
        self.out.extend([level, shape].into_iter().flatten());
        Ok(())
    }

    /// Its size and angle. Over frequency, only the input of the test setup may have a signal (A437).
    fn skip_small_signal(&mut self) -> Result<(), Problem> {
        self.words.eat('=');
        for _ in 0..2 {
            if self.words.is_at_value() {
                self.words.value()?;
                self.words.eat(',');
            }
        }
        Ok(())
    }

    /// `PULSE(0 5 …)`, also without brackets or with a pair in each.
    fn shape(&mut self, name: &str, most: usize) -> Result<String, Problem> {
        let mut values = Vec::new();
        let mut depth = 0;
        let has_brackets = self.words.rest().starts_with('(');
        loop {
            if self.words.eat('(') {
                depth += 1;
            } else if depth > 0 && self.words.eat(')') {
                depth -= 1;
            } else if !self.words.eat(',') {
                if depth == 0 && (has_brackets || !self.words.is_at_value()) {
                    break;
                }
                values.push(self.next_value()?);
            }
        }
        let is_complete = !values.is_empty() && values.len() <= most && (name != "PWL" || values.len() % 2 == 0);
        if !is_complete {
            return Err(format!("{name} does not have {} values", values.len()).into());
        }
        Ok(format!("{name}({})", values.join(" ")))
    }

    fn switch(&mut self, kind: ModelKind) -> Result<(), Problem> {
        let word = self.words.word();
        self.model(&[kind], word)?;
        for state in ["ON", "OFF"] {
            if self.words.eat_word(state) {
                self.out.push(state.to_owned());
            }
        }
        Ok(())
    }

    fn coupling(&mut self) -> Result<(), Problem> {
        while !self.words.is_empty() && !self.words.is_at_value() {
            self.element('L')?;
        }
        if self.out.len() < 3 {
            return Err("it has to couple two inductors or more".into());
        }
        let factor = self.next_value()?;
        self.out.push(factor);
        Ok(())
    }

    fn call(&mut self) -> Result<(), Problem> {
        let mut nets = call_words(&mut self.words);
        let name = names::checked(nets.pop().ok_or("the part that it calls is missing")?)?;
        let Some(part) = self.view.outline.part(self.view.part, name)? else {
            return Err(format!("the part {name} is not in the file").into());
        };
        let called = &self.view.outline.parts[part];
        // One that cannot be read says so itself.
        let is_readable = called.trouble.is_none();
        if is_readable && nets.len() != called.pins.len() {
            return Err(format!("{name} has {} pins, but it is called with {}", called.pins.len(), nets.len()).into());
        }
        for net in nets {
            self.net(net)?;
        }
        self.out.push(name.to_owned());
        let mut given = BTreeSet::new();
        for (value, formula) in self.words.assignments()? {
            let value = names::own(value);
            let index = called.values.find(&value)?;
            let is_preset = index.is_some_and(|index| called.values.get(index).1.is_preset);
            if is_readable && !is_preset || !given.insert(names::key(&value)) {
                return Err(format!("{name} has no value {value} that can be set, or it is set twice").into());
            }
            let formula = self.value(&formula)?;
            self.out.push(format!("{value}={formula}"));
        }
        self.uses.parts.insert(part);
        Ok(())
    }
}

fn not_supported(setting: &str) -> Problem {
    format!("`{setting}=` is not supported here").into()
}
