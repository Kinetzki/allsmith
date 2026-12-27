//! What is known about one component.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{
    Circuit, CircuitId, Component, ComponentId, ComponentSimulation, LibraryRef, Page, Presence, Symbol, TextPlace,
    UnitPlace, check,
};

use super::{
    Schematic,
    components::{Gatherer, Role, Standing},
    field::Field,
    placed::{FOOTPRINT, VALUE},
    places::on_page,
    references::prefix,
    texts::unit_texts,
};
use crate::simulation::{self, DrawnSource, Fields, Found, PINS, Part, merged_pins};

/// Stands in front of the references of symbols that are no parts, such as a logo.
const NO_PART: char = '#';

/// A component whose units are found.
pub(super) struct Draft<'a> {
    reference: String,
    part: Arc<Symbol>,
    units: Vec<Standing<'a>>,
}

impl<'a> Draft<'a> {
    pub fn new(reference: String, unit: Standing<'a>) -> Self {
        Self { reference, part: Arc::clone(&unit.part), units: vec![unit] }
    }

    /// Whether the symbol is one more unit of this component. KiCad goes by the reference alone, so that the units can
    /// come from copies of a symbol that only differ in name.
    pub fn takes(&self, reference: &str, unit: &Standing<'a>) -> bool {
        let is_free = self.units.iter().all(|known| known.number() != unit.number());
        self.reference == reference
            && is_free
            && (self.part.id == unit.part.id || has_same_pins(&self.part, &unit.part))
    }

    pub fn add(&mut self, unit: Standing<'a>) {
        self.units.push(Standing { part: Arc::clone(&self.part), ..unit });
    }

    /// Adds the component to the schematic, unless our model refuses it. Returns its units.
    pub fn complete(mut self, gatherer: &mut Gatherer<'_, 'a>, schematic: &mut Schematic) -> Vec<Standing<'a>> {
        let index = schematic.circuit.components.len();
        let on_pages = self.units.clone();
        // KiCad keeps the texts at all units the same. If they differ, those of the first count.
        self.units.sort_by_key(Standing::number);
        let (component, source) = self.component(gatherer);
        if let Err(reason) = allowed(&component) {
            for unit in &self.units {
                gatherer.losses.add(&unit.file.name, &format!("components: {reason}"), unit.placed.origin);
            }
            return Vec::new();
        }
        let id = component.id;
        if let Some(footprint) = self.footprint(gatherer) {
            schematic.footprints.insert(id, footprint);
        }
        if let (Some(source), Some(unit)) = (source, self.units.first()) {
            gatherer.simulation.add_source(index, source, &unit.file.name, unit.placed.origin);
        }
        for unit in &self.units {
            if let Some(sheet) = gatherer.tree.sheets.get(unit.sheet) {
                schematic.paths.insert(format!("{}/{}", sheet.path_on_board, unit.placed.id), id);
            }
        }
        schematic.circuit.components.push(Arc::new(component));
        let role = |unit: &Standing<'a>| Role::Unit { component: index, number: unit.number() };
        on_pages.into_iter().map(|unit| Standing { role: role(&unit), ..unit }).collect()
    }

    /// Also says what it gives if it is a source.
    fn component(&self, gatherer: &mut Gatherer<'_, 'a>) -> (Component, Option<DrawnSource>) {
        let sheets = &gatherer.tree.sheets;
        let mut presence = Presence::default();
        let (mut is_fitted, mut is_simulated) = (true, true);
        for unit in &self.units {
            presence = presence.and(unit.placed.presence);
            is_fitted &= unit.placed.is_fitted;
            is_simulated &= unit.placed.is_simulated;
            if let Some(sheet) = sheets.get(unit.sheet) {
                presence = presence.and(sheet.presence);
                is_fitted &= sheet.is_fitted;
                is_simulated &= sheet.is_simulated;
            }
        }
        if self.reference.starts_with(NO_PART) {
            presence = Presence { on_board: false, in_bill: false, in_placement: false };
        }
        // Those that stand where the symbol has them need no place of their own.
        let own = |place: TextPlace, usual: TextPlace| Some(place).filter(|place| *place != usual);
        let places = self.units.iter().filter_map(|unit| {
            let texts = unit_texts(unit.placed);
            Some(UnitPlace {
                unit: unit.number(),
                page: *gatherer.pages.get(unit.sheet)?,
                at: on_page(unit.placed.at, unit.file.size),
                turn: unit.placed.turn,
                mirrored: unit.placed.is_mirrored,
                reference_text: texts.and_then(|texts| own(texts.reference, self.part.reference_text)),
                value_text: texts.and_then(|texts| own(texts.value, self.part.value_text)),
            })
        });
        let places = places.collect();
        let value = self.first_text(gatherer, VALUE);
        let mut fields = self.fields(gatherer);
        // KiCad simulates parts that are not fitted, unless somebody excludes them, as we do ourselves when we write a
        // project. What such a part would do is worth knowing for when it is fitted.
        let (simulation, source) = if is_simulated || !is_fitted {
            self.behavior(gatherer, &value, &mut fields, is_simulated)
        } else {
            (Some(ComponentSimulation::LeftOut), None)
        };
        let component = Component {
            id: ComponentId::new(),
            reference: self.reference.clone(),
            symbol: self.part.id,
            footprint: None,
            units: places,
            pins: BTreeMap::new(),
            fitted: is_fitted,
            presence,
            value,
            fields,
            simulation,
        };
        (component, source)
    }

    /// KiCad's fields for it are taken away once they are understood, because nothing here keeps them up to date.
    fn behavior(
        &self,
        gatherer: &mut Gatherer<'_, 'a>,
        value: &str,
        fields: &mut BTreeMap<String, String>,
        is_simulated: bool,
    ) -> (Option<ComponentSimulation>, Option<DrawnSource>) {
        let mut said = Fields::default();
        fields.iter().for_each(|(name, text)| said.take(name, text));
        let part = Part { fields: &said, prefix: prefix(&self.reference), value, symbol: &self.part };
        let found = match gatherer.simulation.of_part(&self.reference, &part) {
            // Nobody misses it before the part is fitted.
            Err(_) | Ok(Found::Nothing | Found::Source(..)) if !is_simulated => return (None, None),
            Ok(Found::Nothing) => return (None, None),
            Ok(Found::ByValue) => (None, None),
            Ok(Found::Model { model, copies }) => (Some(ComponentSimulation::Model { model, copies }), None),
            Ok(Found::Source(drawn, ends)) => {
                let source = DrawnSource { reference: self.reference.clone(), drawn, ends };
                (Some(ComponentSimulation::LeftOut), Some(source))
            }
            Err(reason) => {
                if let Some(unit) = self.units.first() {
                    gatherer.losses.add(&unit.file.name, &simulation::loss(&reason), unit.placed.origin);
                }
                return (None, None);
            }
        };
        fields.retain(|name, _| !Fields::is_one(name));
        found
    }

    /// What the first unit says that has something there.
    fn first_text(&self, gatherer: &mut Gatherer<'_, 'a>, name: &str) -> String {
        let has_text = |unit: &&Standing<'a>| !unit.placed.text(name).is_empty();
        let Some(unit) = self.units.iter().find(has_text) else { return String::new() };
        let text = unit.placed.text(name);
        gatherer.tree.shown(unit.sheet, unit.placed, &self.reference, text, gatherer.losses)
    }

    fn fields(&self, gatherer: &mut Gatherer<'_, 'a>) -> BTreeMap<String, String> {
        let mut fields = BTreeMap::new();
        for unit in &self.units {
            for field in unit.placed.own_fields().filter(|field| !is_empty(field)) {
                if !fields.contains_key(&field.name) {
                    let tree = gatherer.tree;
                    let text = if Fields::is_one(&field.name) {
                        // Folders have names there that only KiCad knows, such as `${KICAD10_SYMBOL_DIR}`.
                        tree.expanded_at(unit.sheet, unit.placed, &self.reference, &field.text).text
                    } else {
                        tree.shown(unit.sheet, unit.placed, &self.reference, &field.text, gatherer.losses)
                    };
                    fields.insert(field.name.clone(), text);
                }
            }
        }
        if self.part.units.len() > 1 {
            // Each unit can say it about its own pins only.
            let pins = merged_pins(self.units.iter().map(|unit| unit.placed.text(PINS)));
            if !pins.is_empty() {
                fields.insert(PINS.to_owned(), pins);
            }
        }
        fields
    }

    fn footprint(&self, gatherer: &mut Gatherer<'_, 'a>) -> Option<LibraryRef> {
        let name = self.first_text(gatherer, FOOTPRINT);
        let footprint = name.parse().ok();
        if footprint.is_none()
            && !name.is_empty()
            && let Some(unit) = self.units.first()
        {
            gatherer.losses.add(&unit.file.name, "footprints without a library", unit.placed.origin);
        }
        footprint
    }
}

/// In KiCad's libraries, a `~` says that there is no data sheet.
fn is_empty(field: &Field) -> bool {
    field.text.is_empty() || (field.name == "Datasheet" && field.text == "~")
}

fn has_same_pins(a: &Symbol, b: &Symbol) -> bool {
    a.units.len() == b.units.len() && a.units.iter().zip(&b.units).all(|(a, b)| a.pins == b.pins)
}

/// Our model checks components only as a part of their circuit.
fn allowed(component: &Component) -> Result<(), String> {
    let pages = component.units.iter().map(|unit| unit.page).collect::<BTreeSet<_>>();
    let pages = pages.into_iter().map(|id| Arc::new(Page::new(id, "Page"))).collect();
    let components = vec![Arc::new(component.clone())];
    let circuit = Circuit { components, ..Circuit::new(CircuitId::new(), "Component", pages) };
    check::circuit(&circuit).map_err(|reason| reason.to_string().replace("components[0].", ""))
}
