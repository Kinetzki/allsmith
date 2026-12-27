//! What a schematic says about its simulation: how its parts behave (A327), which sources it has (A410), and what the
//! simulator is asked for.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use allsmith_electronics_model::{
    Circuit, Component, NetName, Passive, SavedSetup, ShownCurve, SimulationModel, TestSetupId, limits::MAX_TEST_SETUPS,
};

use super::{
    components::{Role, Standing},
    losses::{Losses, Origin},
    nets::{NetNames, Web},
    tree::Tree,
    variables::Expanded,
};
use crate::{
    ModelFiles,
    simulation::{
        Bench, Command, Commands, DrawnSource, Found, Part, Shelf, Times, Workbook, find, lost_command, source_as_model,
    },
    symbol::prefix,
};

/// Of the test setups that come from KiCad (A327).
const NAME: &str = "KiCad";
/// KiCad writes `_` for each of these in the name of a curve.
const NOT_IN_CURVES: [char; 10] = ['%', '(', ')', ',', '[', ']', '<', '>', '~', ' '];

pub(super) struct Simulation<'a> {
    shelf: Shelf<'a>,
    asked: Vec<Asked<'a>>,
    sources: Vec<InCircuit<'a>>,
}

/// A command for the simulator, and where it stands.
struct Asked<'a> {
    file: &'a str,
    origin: Origin,
    text: String,
    command: Command,
    curves: Vec<Curve<'a>>,
}

/// What the simulator shows.
struct Curve<'a> {
    file: &'a str,
    origin: Origin,
    /// Such as `V(/out)`.
    text: &'a str,
}

struct InCircuit<'a> {
    file: &'a str,
    origin: Origin,
    /// Its index among the components.
    component: usize,
    source: DrawnSource,
}

impl<'a> Simulation<'a> {
    /// `order` is that of the pages. `words` is what the texts on each sheet say.
    pub fn new(
        tree: &Tree<'a>,
        order: &[usize],
        words: &[Vec<Expanded>],
        workbook: Option<&'a Workbook>,
        files: ModelFiles<'a>,
        losses: &mut Losses<'a>,
    ) -> Self {
        let mut simulation = Self { shelf: Shelf::new(files), asked: Vec::new(), sources: Vec::new() };
        for index in order {
            let sheet = &tree.sheets[*index];
            let texts = sheet.file.texts.iter().zip(&words[*index]);
            let mut texts: Vec<_> = texts.filter(|(text, _)| sheet.is_simulated && text.is_simulated).collect();
            // From top to bottom, because the order in the file is that of random ids.
            texts.sort_by_key(|(text, _)| (Reverse(text.place.at.y), text.place.at.x));
            for (text, words) in texts {
                if let Some(commands) = Commands::of_text(&words.text) {
                    simulation.ask(&sheet.file.name, text.origin, commands, &[], losses);
                }
            }
        }
        if let Some(Workbook { file, tabs }) = workbook {
            for (index, tab) in tabs.iter().enumerate() {
                let origin = Origin { line: tab.line, item: index as u32 };
                simulation.ask(file, origin, tab.commands.clone(), &tab.curves, losses);
            }
        }
        simulation
    }

    /// The same command can stand on several sheets, and once more in a tab of the simulator.
    fn ask(
        &mut self,
        file: &'a str,
        origin: Origin,
        commands: Commands,
        curves: &'a [String],
        losses: &mut Losses<'a>,
    ) {
        for lost in &commands.lost {
            losses.add(file, lost, origin);
        }
        for (text, command) in commands.known {
            let curves = curves.iter().map(|text| Curve { file, origin, text });
            let is_full = self.asked.len() == MAX_TEST_SETUPS;
            match self.asked.iter_mut().find(|asked| asked.command == command) {
                Some(known) => known.curves.extend(curves),
                None if is_full => {
                    losses.add(file, "further simulation commands", origin);
                }
                None => self.asked.push(Asked { file, origin, text, command, curves: curves.collect() }),
            }
        }
    }

    /// Of all calculations over time.
    fn times(&self) -> impl Iterator<Item = Times> {
        self.asked.iter().filter_map(|asked| asked.command.times())
    }

    /// A source is one that all test setups can have. Any other becomes a model.
    pub fn of_part(&mut self, reference: &str, part: &Part<'_>) -> Result<Found, String> {
        let (drawn, ends) = match find(part, &mut self.shelf)? {
            Found::Source(drawn, ends) => (drawn, ends),
            found => return Ok(found),
        };
        let source = DrawnSource { reference: reference.to_owned(), drawn, ends };
        let mut times: Vec<_> = self.times().map(Some).collect();
        if times.is_empty() {
            times.push(None);
        }
        let fits = times.into_iter().all(|times| source.in_setup(times).is_some());
        let DrawnSource { drawn, ends, .. } = source;
        if fits { Ok(Found::Source(drawn, ends)) } else { source_as_model(part, &mut self.shelf, &drawn) }
    }

    /// `component` is its index in the circuit.
    pub fn add_source(&mut self, component: usize, source: DrawnSource, file: &'a str, origin: Origin) {
        self.sources.push(InCircuit { file, origin, component, source });
    }

    /// Gives the circuit its test setups, and returns the models of its components.
    pub fn finish(
        self,
        circuit: &mut Circuit,
        standing: &[Standing<'a>],
        (web, names): &mut (Web<'_>, NetNames),
        losses: &mut Losses<'a>,
    ) -> Vec<SimulationModel> {
        let pins = PinsOfNets::new(web, standing);
        let mut sources = Vec::new();
        for InCircuit { file, origin, component, source } in &self.sources {
            let [plus, minus] = [&source.ends.plus, &source.ends.minus].map(|number| pins.net_at(*component, number));
            if plus.is_some() && minus.is_some() && plus != minus {
                sources.push(source);
            } else {
                losses.add(file, "sources that are not between two nets", *origin);
            }
        }
        sources.sort_by(|a, b| in_order(&a.reference).cmp(&in_order(&b.reference)));
        let called = pins.names(names);
        let bench =
            Bench { zero: zero(&called), sources, resistors: resistors(circuit, standing), times: self.times().next() };
        let mut setups = Vec::new();
        for Asked { file, origin, text, command, curves } in &self.asked {
            match bench.setup(command) {
                Ok((setup, lost)) => {
                    lost.iter().for_each(|lost| losses.add(file, lost, *origin));
                    setups.push((setup, shown(curves, &called, losses)));
                }
                Err(reason) => losses.add(file, &format!("{}: {reason}", lost_command(text)), *origin),
            }
        }
        if setups.is_empty() && !bench.sources.is_empty() {
            // Nothing else would keep what the sources give.
            setups.extend(bench.setup(&Command::AtRest).ok().map(|(setup, _)| (setup, Vec::new())));
        }
        let named = setups.into_iter().enumerate().map(|(index, (setup, shown))| {
            let name = if index == 0 { NAME.to_owned() } else { format!("{NAME} {}", index + 1) };
            Arc::new(SavedSetup { id: TestSetupId::new(), name, setup, shown })
        });
        let named = named.collect();
        circuit.test_setups = named;
        self.shelf.into_models()
    }
}

/// The nets by their numbers.
struct PinsOfNets<'s> {
    /// By the index of the component and the number of the pin.
    by_pin: HashMap<(usize, &'s str), usize>,
    /// How many pins each net has, also of supply symbols.
    counts: BTreeMap<usize, usize>,
}

impl<'s> PinsOfNets<'s> {
    fn new(web: &mut Web<'s>, standing: &[Standing<'_>]) -> Self {
        let mut pins = Self { by_pin: HashMap::new(), counts: BTreeMap::new() };
        for pin in &web.pins {
            let net = web.joined.first(pin.item);
            *pins.counts.entry(net).or_default() += 1;
            if let Some(Role::Unit { component, .. }) = standing.get(pin.owner).map(|symbol| &symbol.role) {
                pins.by_pin.entry((*component, &pin.pin.number)).or_insert(net);
            }
        }
        pins
    }

    /// None when no other pin is connected to this one.
    fn net_at(&self, component: usize, number: &str) -> Option<usize> {
        self.by_pin.get(&(component, number)).copied().filter(|net| self.counts[net] > 1)
    }

    /// Ours, by those of KiCad. A net without a name has none here.
    fn names(&self, names: &NetNames) -> BTreeMap<String, NetName> {
        let named = self.counts.keys().filter_map(|net| names.get(*net));
        named.map(|chosen| (chosen.path.clone(), chosen.name.clone())).collect()
    }
}

/// `V2` comes before `V10`.
fn in_order(reference: &str) -> (&str, usize, &str) {
    (prefix(reference), reference.len(), reference)
}

/// The references of those that are simulated with their value. KiCad's simulator can change that of no other part.
fn resistors<'c>(circuit: &'c Circuit, standing: &[Standing<'_>]) -> Vec<&'c str> {
    let is_resistor = |unit: &&Standing<'_>| Passive::from_prefix(&unit.part.prefix) == Some(Passive::Resistor);
    let of_unit = |unit: &Standing<'_>| match unit.role {
        Role::Unit { component, .. } => circuit.components.get(component),
        _ => None,
    };
    let has_value = |component: &&Arc<Component>| {
        component.fitted && component.simulation.is_none() && Passive::Resistor.read(&component.value).is_some()
    };
    let resistors = standing.iter().filter(is_resistor).filter_map(of_unit).filter(has_value);
    resistors.map(|component| component.reference.as_str()).collect()
}

/// The net that KiCad's simulator takes for 0 V, unless it is the one that counts here without being named.
fn zero(called: &BTreeMap<String, NetName>) -> Option<NetName> {
    let is_zero = |path: &str| {
        path == "0" || path.ends_with("/0") || path.strip_prefix('/').unwrap_or(path).eq_ignore_ascii_case("gnd")
    };
    let usual = NetName::new("GND");
    let mut zeros = called.iter().filter(|(path, _)| is_zero(path)).map(|(_, name)| name);
    let first = zeros.next()?;
    if *first == usual || zeros.any(|name| *name == usual) { None } else { Some(first.clone()) }
}

/// The voltages of nets, each once. What KiCad's simulator works out from them is lost.
fn shown<'a>(curves: &[Curve<'a>], called: &BTreeMap<String, NetName>, losses: &mut Losses<'a>) -> Vec<ShownCurve> {
    let mut shown = Vec::new();
    for Curve { file, origin, text } in curves {
        let name = text.strip_prefix("V(").and_then(|rest| rest.strip_suffix(')'));
        let is_it = |path: &String| name.is_some_and(|name| path.replace(NOT_IN_CURVES, "_") == name);
        let net = called.iter().find(|(path, _)| is_it(path)).map(|(_, net)| ShownCurve::Net(net.clone()));
        match net {
            Some(net) if shown.contains(&net) => {}
            Some(net) => shown.push(net),
            None => losses.add(file, &format!("shown curves `{text}`"), *origin),
        }
    }
    shown
}
