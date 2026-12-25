//! What is known about one component.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{
    Circuit, CircuitId, Component, ComponentId, LibraryRef, Page, Presence, Symbol, TextPlace, UnitPlace, check,
};

use super::{
    Schematic,
    components::{Gatherer, Role, Standing},
    field::Field,
    placed::{FOOTPRINT, VALUE},
    places::on_page,
    texts::unit_texts,
};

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
        let component = self.component(gatherer);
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
        for unit in &self.units {
            if let Some(sheet) = gatherer.tree.sheets.get(unit.sheet) {
                schematic.paths.insert(format!("{}/{}", sheet.path_on_board, unit.placed.id), id);
            }
        }
        schematic.circuit.components.push(Arc::new(component));
        let role = |unit: &Standing<'a>| Role::Unit { component: index, number: unit.number() };
        on_pages.into_iter().map(|unit| Standing { role: role(&unit), ..unit }).collect()
    }

    fn component(&self, gatherer: &mut Gatherer<'_, 'a>) -> Component {
        let sheets = &gatherer.tree.sheets;
        let mut presence = Presence::default();
        let mut is_fitted = true;
        for unit in &self.units {
            presence = presence.and(unit.placed.presence);
            is_fitted &= unit.placed.is_fitted;
            if let Some(sheet) = sheets.get(unit.sheet) {
                presence = presence.and(sheet.presence);
                is_fitted &= sheet.is_fitted;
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
        Component {
            id: ComponentId::new(),
            reference: self.reference.clone(),
            symbol: self.part.id,
            footprint: None,
            units: places.collect(),
            pins: BTreeMap::new(),
            fitted: is_fitted,
            presence,
            value: self.first_text(gatherer, VALUE),
            fields: self.fields(gatherer),
        }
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
                    let text = tree.shown(unit.sheet, unit.placed, &self.reference, &field.text, gatherer.losses);
                    fields.insert(field.name.clone(), text);
                }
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
    let circuit =
        Circuit { id: CircuitId::new(), name: "Component".to_owned(), pages, components, accepted: Vec::new() };
    check::circuit(&circuit).map_err(|reason| reason.to_string().replace("components[0].", ""))
}
