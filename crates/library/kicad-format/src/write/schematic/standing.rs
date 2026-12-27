//! Which symbols stand on the sheets, and what they say about themselves.

use std::{collections::BTreeSet, rc::Rc};

use allsmith_electronics_model::{
    Circuit, Component, Page, Pin, PinUse, Point, Presence, Supply, Symbol, SymbolUnit, TextPlace, UnitPlace,
};
use allsmith_electronics_state::CircuitState;

use super::{homeless::Homeless, places::rounded};
use crate::{
    left_out::LeftOuts,
    schematic::is_free_name,
    simulation::Fields,
    write::{
        footprint::{DATASHEET, DESCRIPTION},
        ids::derived,
        names::Names,
        simulation::Simulation,
    },
};

/// Begins the references of symbols that are no parts.
const NO_PART: char = '#';
/// Of supply symbols whose library says something else.
const SUPPLY: &str = "#PWR";

/// Everything as people see it.
#[derive(Debug)]
pub(super) struct About {
    pub reference: String,
    pub value: String,
    pub footprint: String,
    /// Names and texts of all other fields, beginning with the two that every symbol of KiCad has.
    pub fields: Vec<(String, String)>,
    pub presence: Presence,
    pub is_fitted: bool,
    /// Whether KiCad's simulator has to go without it.
    pub is_out_of_simulation: bool,
}

/// One unit of a symbol on a sheet.
pub(super) struct Standing<'a> {
    pub symbol: &'a Symbol,
    pub about: Rc<About>,
    /// None for a supply symbol.
    pub component: Option<&'a Component>,
    pub id: String,
    /// Where it stands here.
    pub at: Point,
    /// The same with the nearest point that KiCad can put it at.
    pub place: UnitPlace,
}

impl<'a> Standing<'a> {
    pub fn unit(&self) -> Option<&'a SymbolUnit> {
        self.symbol.units.get(usize::from(self.place.unit).checked_sub(1)?)
    }

    /// Where its reference and its value stand, as seen from the symbol.
    pub fn texts(&self) -> [TextPlace; 2] {
        let place = &self.place;
        [place.reference_text.unwrap_or(self.symbol.reference_text), place.value_text.unwrap_or(self.symbol.value_text)]
    }
}

/// All symbols of a circuit.
pub(super) struct Gatherer<'a> {
    pub state: &'a CircuitState,
    pub names: &'a Names,
    pub simulation: Simulation<'a>,
    pub left_out: LeftOuts,
    /// The file that messages name.
    pub file: String,
}

pub(super) struct Gathered<'a> {
    pub standing: Vec<Standing<'a>>,
    pub left_out: LeftOuts,
    pub simulation: Simulation<'a>,
}

impl<'a> Gatherer<'a> {
    pub fn gather(mut self) -> Gathered<'a> {
        let circuit: &'a Circuit = &self.state.circuit;
        let mut standing = Vec::new();
        let mut homeless = Homeless::beside(circuit.pages.first());
        for component in &circuit.components {
            let Some(symbol) = self.state.symbols.get(&component.symbol) else {
                self.leave_out("components whose symbol is missing");
                continue;
            };
            self.note_pins(component, symbol);
            let about = Rc::new(self.about(component, symbol));
            for (index, place) in self.places(component, symbol, &mut homeless).into_iter().enumerate() {
                let id = component.id.to_string();
                let id = if index == 0 { id } else { derived(&format!("{id}:unit:{}", place.unit)) };
                standing.push(placed(symbol, Rc::clone(&about), Some(component), id, place));
            }
        }
        let mut references = References::new(circuit);
        for page in &circuit.pages {
            for supply in &page.supplies {
                let Some(symbol) = self.state.symbols.get(&supply.symbol) else {
                    self.leave_out("supply symbols whose symbol is missing");
                    continue;
                };
                standing.push(self.supply(page, supply, symbol, &mut references));
            }
        }
        circuit.test_setups.iter().for_each(|_| self.leave_out("test setups"));
        Gathered { standing, left_out: self.left_out, simulation: self.simulation }
    }

    fn leave_out(&mut self, what: &str) {
        self.left_out.add_unwritten(what, &self.file);
    }

    fn note_pins(&mut self, component: &Component, symbol: &Symbol) {
        let numbers: BTreeSet<&str> = symbol.pins().map(|pin| pin.number.as_str()).collect();
        for _ in component.pins.keys().filter(|number| !numbers.contains(number.as_str())) {
            self.leave_out("nets of pins that their symbol does not have");
        }
    }

    /// The units that stand on pages, and those that have to stand somewhere, because KiCad knows no others.
    fn places(&mut self, component: &'a Component, symbol: &'a Symbol, homeless: &mut Homeless) -> Vec<UnitPlace> {
        let is_known = |unit: u16| (1..=symbol.units.len()).contains(&usize::from(unit));
        let mut places: Vec<UnitPlace> = component.units.iter().filter(|place| is_known(place.unit)).copied().collect();
        for _ in places.len()..component.units.len() {
            self.leave_out("units that their symbol does not have");
        }
        let has_none = places.is_empty();
        let units = || (1_u16..).zip(&symbol.units);
        let is_placed = |number: u16| component.units.iter().any(|place| place.unit == number);
        let placed = units().filter(|(number, _)| is_placed(*number)).flat_map(|(_, unit)| &unit.pins);
        let mut numbers: BTreeSet<&str> = placed.map(|pin| pin.number.as_str()).collect();
        for (number, unit) in units().filter(|(number, _)| !is_placed(*number)) {
            let has_net = |pin: &Pin| {
                let is_named = matches!(component.pins.get(&pin.number), Some(PinUse::Net { .. }));
                pin.connects() && !numbers.contains(&*pin.number) && (is_named || pin.supply_net().is_some())
            };
            if unit.pins.iter().any(has_net) || (has_none && number == 1) {
                self.leave_out("that units stand on no page");
                places.extend(homeless.place(component, unit, number));
                numbers.extend(unit.pins.iter().map(|pin| pin.number.as_str()));
            }
        }
        places
    }

    fn about(&mut self, component: &Component, symbol: &Symbol) -> About {
        let reference = &component.reference;
        if reference.starts_with(NO_PART) {
            self.leave_out("references that mean something else in KiCad");
        } else if !reference.ends_with(|letter: char| letter.is_ascii_digit()) {
            self.leave_out("references that KiCad wants to end in a number");
        }
        let footprint = component.footprint.map(|id| self.names.known_footprint(id));
        if footprint == Some(None) {
            self.leave_out("footprints that the project does not have");
        }
        let simulated = self.simulation.of(component, symbol);
        simulated.lost.iter().for_each(|lost| self.leave_out(lost));
        let given = |name: &str| component.fields.get(name).cloned().unwrap_or_default();
        let mut fields = [DATASHEET, DESCRIPTION].map(|name| (name.to_owned(), given(name))).to_vec();
        for (name, text) in &component.fields {
            if Fields::is_one(name) && !simulated.fields.is_empty() {
                // Whoever gave the component its model has replaced what KiCad once knew about it.
                continue;
            }
            if is_free_name(name) {
                fields.push((name.clone(), text.clone()));
            } else if name != DATASHEET && name != DESCRIPTION {
                self.leave_out("fields that are called like those of KiCad");
            }
        }
        fields.extend(simulated.fields);
        About {
            reference: reference.clone(),
            value: component.value.clone(),
            footprint: footprint.flatten().unwrap_or_default(),
            fields,
            presence: component.presence,
            is_fitted: component.fitted,
            is_out_of_simulation: simulated.is_left_out,
        }
    }

    fn supply(&self, page: &Page, supply: &Supply, symbol: &'a Symbol, references: &mut References) -> Standing<'a> {
        let about = About {
            reference: references.next(&symbol.prefix),
            value: self.names.nets.shown(&supply.net).to_owned(),
            footprint: String::new(),
            fields: [DATASHEET, DESCRIPTION].map(|name| (name.to_owned(), String::new())).to_vec(),
            presence: symbol.presence,
            is_fitted: true,
            is_out_of_simulation: false,
        };
        let Supply { at, turn, mirrored, .. } = *supply;
        let place = UnitPlace { unit: 1, page: page.id, at, turn, mirrored, reference_text: None, value_text: None };
        placed(symbol, Rc::new(about), None, supply.id.to_string(), place)
    }
}

fn placed<'a>(
    symbol: &'a Symbol,
    about: Rc<About>,
    component: Option<&'a Component>,
    id: String,
    place: UnitPlace,
) -> Standing<'a> {
    Standing { symbol, about, component, id, at: place.at, place: UnitPlace { at: rounded(place.at), ..place } }
}

/// Numbers for the supply symbols, which have none here.
struct References {
    /// In small letters.
    taken: BTreeSet<String>,
    last: u32,
}

impl References {
    fn new(circuit: &Circuit) -> Self {
        Self { taken: circuit.components.iter().map(|part| part.reference.to_lowercase()).collect(), last: 0 }
    }

    fn next(&mut self, prefix: &str) -> String {
        let prefix = if prefix.starts_with(NO_PART) { prefix } else { SUPPLY };
        loop {
            self.last += 1;
            let reference = format!("{prefix}{:02}", self.last);
            if !self.taken.contains(&reference.to_lowercase()) {
                return reference;
            }
        }
    }
}
