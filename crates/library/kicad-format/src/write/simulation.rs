//! How the parts of a circuit behave, as KiCad keeps it (A327): a file for each model, and fields at the symbols that
//! say which model a part has and which pin is which.

mod drawn;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock},
};

use allsmith_electronics_model::{
    Behavior, Component, ComponentSimulation, ModelCopy, Passive, SimulationModel, SimulationModelId, Symbol, check,
};
use allsmith_electronics_state::CircuitState;
use allsmith_model_reader::{read_again, usable_name, with_names};
use regex::Regex;

use super::file_names::{Taken, file_name};
use crate::{
    reader::shortened,
    simulation::{Fields, PartModel, loss, model_file, numbers_of_pins, reason, written_number},
};

/// For a model that is called nothing that a file can be called.
const NAMELESS: &str = "model";

/// The values that KiCad understands as they are meant. It misses the end of `4k02`, and `1F` is a femtofarad to it.
static UNDERSTOOD: LazyLock<Regex> = LazyLock::new(|| {
    let size = "(?:[pnu\u{B5}\u{3BC}mkKMG]|M[eE][gG])";
    let whole = format!("[0-9]+(?:\\.[0-9]+)? ?(?:{size}(?:[FfHhR\u{3A9}\u{2126}]|ohm)?|[HR\u{3A9}\u{2126}]|ohm)?");
    let split = format!("[0-9]+(?:{size}[1-9]+[FfHhR\u{3A9}\u{2126}]?|R[1-9]+)");
    Regex::new(&format!("^(?:{whole}|{split})$")).expect("the expression is valid")
});

/// What KiCad gets to know about a component.
#[derive(Debug, Default)]
pub(super) struct Said {
    /// Names and texts.
    pub fields: Vec<(String, String)>,
    /// Whether its simulator leaves the component out.
    pub is_left_out: bool,
    /// What it has no place for.
    pub lost: Vec<String>,
}

/// The models of a circuit on their way into files.
pub(super) struct Simulation<'a> {
    state: &'a CircuitState,
    /// A model that cannot be used has the reason in its place.
    models: BTreeMap<SimulationModelId, Result<Library, String>>,
    /// The names of all parts. The simulator gets all files at once, and takes one for another of the same name (F56).
    parts: Taken,
}

/// A file with a model.
struct Library {
    /// What people call the model.
    name: String,
    path: String,
    notes: Vec<String>,
    /// The part in it that is the model.
    entry: String,
    pins: Vec<String>,
    lines: Vec<String>,
    /// Numbers that the model has instead of its own, such as ` gain=1000 offset=0.001`.
    changed: String,
    /// The names of parts that are there for the pins of a component, and what stands behind each name.
    joined: Vec<(String, Vec<String>)>,
}

impl<'a> Simulation<'a> {
    /// `project` is the name that the files of the project have.
    pub fn new(state: &'a CircuitState, project: &str) -> Self {
        let mut models: Vec<&SimulationModel> = state.simulation_models.values().map(Arc::as_ref).collect();
        models.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id)));
        let (mut files, mut parts) = (Taken::default(), Taken::default());
        // They come before the parts inside of them, because people only see these names.
        let entries: Vec<String> = models.iter().map(|model| parts.free(entry(model))).collect();
        let models = models.into_iter().zip(entries).map(|(model, entry)| {
            let path = format!("{project}.models/{}.lib", files.free(file_name(&model.name, NAMELESS)));
            (model.id, Library::new(model, path, entry, &mut parts))
        });
        let models = models.collect();
        Self { state, models, parts }
    }

    pub fn of(&mut self, component: &Component, symbol: &Symbol) -> Said {
        let mut said = match &component.simulation {
            Some(ComponentSimulation::Model { model, copies, .. }) => {
                let said = match self.models.get_mut(model) {
                    Some(Ok(library)) => library.fields(copies, symbol, &mut self.parts).map(|fields| {
                        let doubt = older_value(component).map(|doubt| lost(&library.name, &doubt));
                        Said { fields, lost: doubt.into_iter().collect(), ..Said::default() }
                    }),
                    Some(Err(reason)) => Err(reason.clone()),
                    None => Err(loss("the project does not have it")),
                };
                said.unwrap_or_else(|reason| Said { lost: vec![reason], ..Said::default() })
            }
            Some(ComponentSimulation::LeftOut) => {
                return drawn::source(component, symbol, &self.state.circuit.test_setups)
                    .unwrap_or_else(|| Said { is_left_out: true, ..Said::default() });
            }
            // Whoever changes the value in KiCad has to change such a field, too. So it is only there for a simulation.
            None if self.state.circuit.test_setups.is_empty() => Said::default(),
            None => Said { fields: size(component, symbol).unwrap_or_default(), ..Said::default() },
        };
        // KiCad does not care about that in a simulation.
        said.is_left_out = !component.fitted;
        said
    }

    /// Their paths in the project and what is in them.
    pub fn into_files(self) -> Vec<(String, String)> {
        let libraries = self.models.into_values().flatten();
        let mut files: Vec<_> = libraries.map(|library| (library.path.clone(), library.text())).collect();
        files.sort();
        files
    }
}

/// What a symbol of a library says about its model, and the text of the file at `path` with that. `others` are the
/// texts of the files beside it. A model that one of them has already keeps its name. Otherwise it gets names that none
/// of them has, because the simulator gets all files at once.
pub(super) fn of_symbol(
    symbol: &Symbol,
    PartModel { model, copies }: &PartModel,
    path: &str,
    others: &[&str],
) -> Result<(Vec<(String, String)>, String), String> {
    let mut parts = Taken::of(others.iter().flat_map(|file| names_of_parts(file)));
    let mut library = Library::new(model, path.to_owned(), entry(model), &mut Taken::default())?;
    let text = library.lines.join("\n");
    if !others.iter().any(|file| file.contains(&text)) {
        let entry = parts.free(library.entry);
        library = Library::new(model, path.to_owned(), entry, &mut parts)?;
    }
    let fields = library.fields(copies, symbol, &mut parts)?;
    Ok((fields, library.text()))
}

/// Of a file with models.
fn names_of_parts(file: &str) -> impl Iterator<Item = &str> {
    file.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        words.next().filter(|word| word.eq_ignore_ascii_case(".subckt"))?;
        words.next()
    })
}

/// What the part of a model is called, if no other one is.
fn entry(model: &SimulationModel) -> String {
    model.behavior.text().map_or_else(|| usable_name(&model.name), |text| text.entry.clone())
}

impl Library {
    /// The error is what gets lost with a model that cannot be written.
    fn new(model: &SimulationModel, path: String, entry: String, parts: &mut Taken) -> Result<Self, String> {
        Self::read(model, path, entry, parts).map_err(|reason| lost(&model.name, &reason))
    }

    /// Somebody could have changed the text in the project by hand, so it goes through the filter once more.
    fn read(model: &SimulationModel, path: String, entry: String, parts: &mut Taken) -> Result<Self, String> {
        check::simulation_model(model).map_err(|reason| reason.to_string())?;
        let made;
        let text = match &model.behavior {
            Behavior::File(text) | Behavior::Generic(text) => text,
            Behavior::DataSheet(values) => {
                made = model_file::text_of(values);
                &made
            }
        };
        let read = read_again(&text.entry, &text.lines).map_err(|refused| reason(&refused))?;
        if read.pins != text.pins {
            return Err(format!("its pins are {}, and not {}", read.pins.join(", "), text.pins.join(", ")));
        }
        let is_known = |wanted: &&String| {
            read.needs.iter().chain(read.presets.keys()).any(|known| known.eq_ignore_ascii_case(wanted))
        };
        if let Some(unknown) = text.values.keys().find(|name| !is_known(name)) {
            return Err(format!("it has no value for `{unknown}`"));
        }
        let given = |name: &String| {
            let (_, value) = text.values.iter().find(|(given, _)| given.eq_ignore_ascii_case(name))?;
            Some(format!(" {name}={}", written_number(value.get())))
        };
        let needed = read.needs.iter().map(|name| given(name).ok_or_else(|| format!("nobody says what `{name}` is")));
        let needed = needed.collect::<Result<String, _>>()?;
        let changed = read.presets.keys().filter_map(given).collect();

        let mut names = BTreeMap::from([(text.entry.to_lowercase(), entry.clone())]);
        for head in read.lines.iter().filter_map(|line| line.strip_prefix(".subckt ")) {
            let name = head.split(' ').next().unwrap_or(head);
            names.entry(name.to_lowercase()).or_insert_with(|| parts.free(name.to_owned()));
        }
        let named = |name: &str| match names.get(&name.to_lowercase()) {
            Some(other) if !other.eq_ignore_ascii_case(name) => other.clone(),
            _ => name.to_owned(),
        };
        let mut lines = with_names(&read.lines, named);
        if let Some(head) = lines.first_mut() {
            head.push_str(&needed);
        }
        let (name, notes) = (model.name.clone(), model_file::notes(model, &read.needs));
        Ok(Self { name, path, notes, entry, pins: read.pins, lines, changed, joined: Vec::new() })
    }

    /// For a component that has this model, or a symbol. The error is what gets lost when it cannot have it.
    fn fields(
        &mut self,
        copies: &[ModelCopy],
        symbol: &Symbol,
        parts: &mut Taken,
    ) -> Result<Vec<(String, String)>, String> {
        self.with_pins(copies, symbol, parts).map_err(|reason| lost(&self.name, &reason))
    }

    fn with_pins(
        &mut self,
        copies: &[ModelCopy],
        symbol: &Symbol,
        parts: &mut Taken,
    ) -> Result<Vec<(String, String)>, String> {
        if let Some(unknown) = copies.iter().flat_map(BTreeMap::keys).find(|pin| !self.pins.contains(pin)) {
            return Err(format!("it has no pin `{unknown}`"));
        }
        let all = numbers_of_pins(symbol);
        let used: BTreeSet<&str> = copies.iter().flat_map(BTreeMap::values).map(String::as_str).collect();
        let numbers: Vec<&str> = all.iter().copied().filter(|number| used.contains(number)).collect();
        check_numbers(&numbers)?;
        let mut changed = "";
        let (name, places): (_, Vec<(String, String)>) = match copies {
            [copy] if copy.len() == numbers.len() => {
                changed = self.changed.trim_start();
                let pin_at = |number: &str| copy.iter().find(|(_, at)| *at == number).map(|(pin, _)| pin.clone());
                let places = numbers.iter().filter_map(|number| Some(((*number).to_owned(), pin_at(number)?)));
                // KiCad connects a pin that is not mentioned, but not one that is at a number that the symbol lacks.
                let open = (1..).map(|index| format!("open{index}")).filter(|name| !all.contains(&name.as_str()));
                let open = open.zip(self.pins.iter().filter(|pin| !copy.contains_key(*pin)).cloned());
                (self.entry.clone(), places.chain(open).collect())
            }
            _ => {
                let lines = model_file::joined(&self.entry, &self.pins, copies, &numbers, &self.changed);
                let known = self.joined.iter().find(|(_, known)| *known == lines).map(|(name, _)| name.clone());
                let name = known.unwrap_or_else(|| {
                    let name = parts.free(format!("{}_x{}", self.entry, copies.len()));
                    self.joined.push((name.clone(), lines));
                    name
                });
                let places = (1..).zip(&numbers).map(|(place, number)| ((*number).to_owned(), format!("p{place}")));
                (name, places.collect())
            }
        };
        let pins: Vec<String> = places.iter().map(|(number, pin)| format!("{number}={pin}")).collect();
        let pins = pins.join(" ");
        Ok(fields(&[
            ("Sim.Device", "SUBCKT"),
            ("Sim.Library", &self.path),
            ("Sim.Name", &name),
            ("Sim.Pins", &pins),
            ("Sim.Params", changed),
        ]))
    }

    fn text(&self) -> String {
        let commented = |notes: &[String]| notes.iter().map(|note| format!("* {note}\n")).collect::<String>();
        let mut text = format!("{}{}\n", commented(&self.notes), self.lines.join("\n"));
        for (name, lines) in &self.joined {
            text.push('\n');
            text.push_str(&commented(&model_file::notes_of_joined()));
            text.push_str(&format!(".subckt {name} {}\n.ends {name}\n", lines.join("\n")));
        }
        text
    }
}

fn lost(model: &str, reason: &str) -> String {
    loss(&format!("{model}: {reason}"))
}

/// That the model of a component was chosen for another value than the one it has (A457).
fn older_value(component: &Component) -> Option<String> {
    let first = shortened(component.value_of_model()?);
    let now = match component.value.trim() {
        "" => "no value any more".to_owned(),
        value => format!("the value {}", shortened(value)),
    };
    Some(format!("it was chosen for {first}, but {} has {now}", component.reference))
}

/// Those that say something.
fn fields(all: &[(&str, &str)]) -> Vec<(String, String)> {
    let said = all.iter().filter(|(_, text)| !text.is_empty());
    said.map(|(name, text)| ((*name).to_owned(), (*text).to_owned())).collect()
}

/// They stand in a field between blanks, in front of a `=`, and KiCad looks for variables there.
fn check_numbers(numbers: &[&str]) -> Result<(), String> {
    let is_sign = |sign: char| sign.is_whitespace() || "={}".contains(sign);
    match numbers.iter().find(|number| number.contains(is_sign)) {
        Some(number) => Err(format!("KiCad cannot say which pin `{number}` is")),
        None if numbers.is_empty() => Err("none of its pins belongs to the component".to_owned()),
        None => Ok(()),
    }
}

/// The size of a resistor, a capacitor or an inductor, if KiCad would not find it out by itself. It goes by the
/// reference, and we by the symbol.
fn size(component: &Component, symbol: &Symbol) -> Option<Vec<(String, String)>> {
    let letter = &symbol.prefix;
    let size = Passive::from_prefix(letter)?.read(&component.value)?;
    let is_said = component.fields.keys().any(|name| Fields::is_one(name));
    let is_understood = component.reference.starts_with(letter) && UNDERSTOOD.is_match(&component.value);
    if is_said || is_understood || numbers_of_pins(symbol).len() != 2 {
        return None;
    }
    let size = format!("{}={}", letter.to_lowercase(), written_number(size.get()));
    Some(fields(&[("Sim.Device", letter), ("Sim.Params", &size)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_values_that_kicad_understands_stand_alone() {
        for value in [
            "10",
            "4.7",
            "10k",
            "4k7",
            "4K7",
            "1M",
            "1.5Meg",
            "10 k",
            "100n",
            "100nF",
            "4u7F",
            "10\u{B5}F",
            "4.7 kΩ",
            "0",
            "10R",
            "4R7",
            "10mH",
            "22 uH",
            "10H",
            "47ohm",
            "100m",
            "2m2",
        ] {
            assert!(UNDERSTOOD.is_match(value), "{value}");
        }
        for value in ["4k02", "10k0", "0R05", "R47", "1F", "10uF/25V", "100n 50V", "10 Ohm", "10k 1%", "1e3", "", "10P"]
        {
            assert!(!UNDERSTOOD.is_match(value), "{value}");
        }
    }
}
