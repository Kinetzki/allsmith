//! The models that components behave like.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    Behavior, DataSheet, ModelOrigin, ModelText, OutputStage, SimulationModel, SimulationModelId,
};
use allsmith_model_reader::{Model, ModelKind, read_again, with_own_names};
use allsmith_simulation_state::{Names, PartInBasis, UsedModel};

use crate::{Deck, DeckError, line};

/// Of the gate, in farads times ohms of the on-resistance. The quickest real transistors have about as much.
const LEAST_GATE_CAPACITANCE: f64 = 5e-12;

/// In the order in which the circuit uses them first.
#[derive(Default)]
pub struct Models {
    used: Vec<Used>,
    places: BTreeMap<SimulationModelId, usize>,
}

struct Used {
    name: String,
    origin: ModelOrigin,
    lacks: Option<&'static str>,
    components: Vec<PartInBasis>,
    text: Text,
}

/// What the simulator gets of a model.
struct Text {
    /// The part in it that a component is.
    entry: String,
    pins: Vec<String>,
    lines: Vec<String>,
    /// Numbers that it takes instead of its own.
    changed: Vec<(String, f64)>,
    /// Numbers that it asks for.
    needed: Vec<(String, f64)>,
    /// Groups of pins that current can flow between at rest, by their places.
    conducting: Vec<Vec<usize>>,
    /// How many amplifying stages it counts as. Two of them can hold each other in one of several states.
    stages: usize,
    /// The places of gate and source, when there is no capacitance between them, and what a real transistor has there at
    /// least, in farads.
    bare_gate: Option<([usize; 2], f64)>,
}

impl Models {
    /// Its place among them. Whoever has changed the project by hand could have put anything into a text, so each is
    /// read again.
    pub fn place_of(&mut self, model: &Arc<SimulationModel>, part: PartInBasis) -> Result<usize, DeckError> {
        let place = match self.places.get(&model.id) {
            Some(place) => *place,
            None => {
                let text = match &model.behavior {
                    Behavior::File(text) | Behavior::Generic(text) => from_text(&model.name, text)?,
                    Behavior::DataSheet(values) => from_values(values),
                };
                let (name, origin, lacks) = (model.name.clone(), model.behavior.origin(), model.behavior.lacks());
                self.used.push(Used { name, origin, lacks, components: Vec::new(), text });
                self.places.insert(model.id, self.used.len() - 1);
                self.used.len() - 1
            }
        };
        self.used[place].components.push(part);
        Ok(place)
    }

    pub fn pins(&self, place: usize) -> &[String] {
        &self.used[place].text.pins
    }

    pub fn conducting(&self, place: usize) -> &[Vec<usize>] {
        &self.used[place].text.conducting
    }

    pub fn stages(&self, place: usize) -> usize {
        self.used[place].text.stages
    }

    pub fn bare_gate(&self, place: usize) -> Option<([usize; 2], f64)> {
        self.used[place].text.bare_gate
    }

    /// Each in a part of its own, so that equal names in two files never meet (F48). For the names of parts that is not
    /// enough: the simulator takes one for the other all the same (F56).
    pub fn write(&self, text: &mut String) {
        for (index, Used { text: model, .. }) in self.used.iter().enumerate() {
            let name = Names::of_model(index);
            let mark = format!("_{name}");
            let pins: Vec<String> = (1..=model.pins.len()).map(|number| format!("p{number}")).collect();
            let pins = pins.join(" ");
            let changed: String = model.changed.iter().map(|(name, value)| format!(" {name}={value:e}")).collect();
            line(text, format_args!(".subckt {name} {pins}"));
            line(text, format_args!("x1 {pins} {}{mark}{changed}", model.entry));
            for (name, value) in &model.needed {
                line(text, format_args!(".param {name}={value:e}"));
            }
            for written in with_own_names(&model.lines, &mark) {
                line(text, format_args!("{written}"));
            }
            line(text, format_args!(".ends {name}"));
        }
    }

    pub fn into_basis(self) -> Vec<UsedModel> {
        self.used
            .into_iter()
            .map(|Used { name, origin, lacks, components, .. }| UsedModel { name, origin, lacks, components })
            .collect()
    }
}

impl Deck {
    /// Refuses the model that this line of the text belongs to, for a reason that only the simulator finds. None for a
    /// line behind the models. The first line is 1.
    pub fn refused_at(&self, line: usize, reason: &str) -> Option<DeckError> {
        let is_before = |place: &usize| {
            let end = format!(".ends {}", Names::of_model(*place));
            self.text.lines().take(line).any(|line| line == end)
        };
        let model = self.basis.models.get((0..).take_while(is_before).count())?.name.clone();
        let statement = self.text.lines().nth(line.checked_sub(1)?)?.to_owned();
        Some(DeckError::ModelRefused { model, line: None, statement, reason: reason.to_owned() })
    }
}

fn from_text(name: &str, text: &ModelText) -> Result<Text, DeckError> {
    let refused = |line, statement, reason| DeckError::ModelRefused { model: name.to_owned(), line, statement, reason };
    let model = read_again(&text.entry, &text.lines)
        .map_err(|refusal| refused(refusal.line, refusal.statement, refusal.reason))?;
    let Model { name: entry, kind, pins, lines, needs, presets, .. } = model;
    let about_it = |reason: String| refused(None, String::new(), reason);
    if !pins.iter().map(|pin| pin.to_lowercase()).eq(text.pins.iter().map(|pin| pin.to_lowercase())) {
        return Err(about_it(format!("the project says that its pins are {}", text.pins.join(", "))));
    }
    let is_same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let given = |wanted: &str| text.values.iter().find(|(name, _)| is_same(name, wanted)).map(|(_, value)| value.get());
    let needed: Result<_, _> = needs.iter().map(|name| Ok((name.clone(), given(name).ok_or(name)?))).collect();
    let needed = needed.map_err(|missing: &String| about_it(format!("it needs a number for {missing}")))?;
    if let Some(unknown) =
        text.values.keys().find(|name| !needs.iter().chain(presets.keys()).any(|known| is_same(known, name)))
    {
        return Err(about_it(format!("it knows no value {unknown}")));
    }
    let changed = presets.keys().filter_map(|name| Some((name.clone(), given(name)?))).collect();
    let conducting = conducting(kind, pins.len());
    Ok(Text { entry, pins, lines, changed, needed, conducting, stages: stages(kind), bare_gate: None })
}

fn stages(kind: ModelKind) -> usize {
    match kind {
        // Nobody knows what is in a whole part, and a switch can remember whether it was on.
        ModelKind::Part | ModelKind::Switch | ModelKind::CurrentSwitch => 2,
        ModelKind::Npn | ModelKind::Pnp | ModelKind::Nmos | ModelKind::Pmos | ModelKind::Njf | ModelKind::Pjf => 1,
        ModelKind::Diode | ModelKind::Resistor | ModelKind::Capacitor | ModelKind::Inductor => 0,
    }
}

fn conducting(kind: ModelKind, pins: usize) -> Vec<Vec<usize>> {
    match kind {
        ModelKind::Capacitor => Vec::new(),
        // The gate does not take part.
        ModelKind::Nmos | ModelKind::Pmos => vec![vec![0, 2]],
        ModelKind::Switch => vec![vec![0, 1]],
        ModelKind::CurrentSwitch => vec![vec![0, 1], vec![2, 3]],
        ModelKind::Part
        | ModelKind::Diode
        | ModelKind::Npn
        | ModelKind::Pnp
        | ModelKind::Njf
        | ModelKind::Pjf
        | ModelKind::Resistor
        | ModelKind::Inductor => vec![(0..pins).collect()],
    }
}

fn from_values(values: &DataSheet) -> Text {
    let lines = allsmith_model_maker::lines(values);
    let entry = lines[0].split(' ').nth(1).expect("a part has a name").to_owned();
    let pins: Vec<String> = values.pins().iter().map(|pin| (*pin).to_owned()).collect();
    let conducting = match values {
        DataSheet::Capacitor { .. } | DataSheet::Switch { is_closed: false, .. } => Vec::new(),
        DataSheet::Mosfet { .. } => vec![vec![0, 2]],
        // The inputs take no current, and an open collector holds nothing by itself.
        DataSheet::OpAmp { .. } | DataSheet::Comparator { output: OutputStage::PushPull, .. } => vec![vec![2, 3, 4]],
        DataSheet::Comparator { output: OutputStage::OpenCollector, .. } => vec![vec![2, 3]],
        DataSheet::Diode { .. }
        | DataSheet::ZenerDiode { .. }
        | DataSheet::Led { .. }
        | DataSheet::BipolarTransistor { .. }
        | DataSheet::LinearRegulator { .. }
        | DataSheet::Battery { .. }
        | DataSheet::Inductor { .. }
        | DataSheet::Switch { is_closed: true, .. }
        | DataSheet::Fuse { .. } => vec![(0..pins.len()).collect()],
    };
    let stages = match values {
        DataSheet::OpAmp { .. } | DataSheet::Comparator { .. } => 2,
        DataSheet::BipolarTransistor { .. } | DataSheet::Mosfet { .. } | DataSheet::LinearRegulator { .. } => 1,
        DataSheet::Diode { .. }
        | DataSheet::ZenerDiode { .. }
        | DataSheet::Led { .. }
        | DataSheet::Battery { .. }
        | DataSheet::Capacitor { .. }
        | DataSheet::Inductor { .. }
        | DataSheet::Switch { .. }
        | DataSheet::Fuse { .. } => 0,
    };
    let bare_gate = match values {
        DataSheet::Mosfet { on_resistance, input_capacitance: None, .. } => {
            Some(([1, 2], LEAST_GATE_CAPACITANCE / on_resistance.get()))
        }
        _ => None,
    };
    Text { entry, pins, lines, changed: Vec::new(), needed: Vec::new(), conducting, stages, bare_gate }
}
