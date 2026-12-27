use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

use allsmith_doc_checks::{Check, DocError, Within, ensure, find_mut, invalid, not_found, position, unused_id};
use allsmith_ids::{ComponentId, PageId};

use super::{
    accepted::{accept, take_back},
    items::none_left,
    nets, page, simulation,
};
use crate::{
    Catalog, Circuit, CircuitEdit, Component, ComponentSimulation, Details, Label, Page, PageText, PinUse, Size,
    Supply, Symbol, SymbolKind, UnitPlace, Wire, check,
    limits::{MAX_COMPONENTS, MAX_PAGES, MAX_PINS},
};

pub fn edited_circuit(circuit: &Circuit, catalog: Catalog, edits: &[CircuitEdit]) -> Result<Circuit, DocError> {
    let mut editor = CircuitEditor::new(circuit.clone());
    for (index, edit) in edits.iter().enumerate() {
        editor.carry_out(catalog, edit).within_item("edits", index)?;
    }
    Ok(editor.into_circuit())
}

/// Carries out one edit after the other. It finds components without looking through all of them, so that a change can
/// bring in thousands. After an error, what it holds is of no use.
pub struct CircuitEditor {
    circuit: Circuit,
    by_id: HashMap<ComponentId, usize>,
    /// In small letters.
    by_reference: HashMap<String, usize>,
    /// For a prefix, the first number that may be free.
    next_numbers: HashMap<String, u32>,
}

impl CircuitEditor {
    pub fn new(circuit: Circuit) -> Self {
        let (by_id, by_reference) = (HashMap::new(), HashMap::new());
        let mut editor = Self { circuit, by_id, by_reference, next_numbers: HashMap::new() };
        editor.look_through();
        editor
    }

    pub fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    pub fn into_circuit(self) -> Circuit {
        self.circuit
    }

    /// Whether written large or small.
    pub fn by_reference(&self, reference: &str) -> Option<&Arc<Component>> {
        self.by_reference.get(&reference.to_lowercase()).map(|place| &self.circuit.components[*place])
    }

    pub fn component(&self, id: ComponentId) -> Option<&Arc<Component>> {
        self.by_id.get(&id).map(|place| &self.circuit.components[*place])
    }

    pub fn carry_out(&mut self, catalog: Catalog, edit: &CircuitEdit) -> Check {
        let pages = &mut self.circuit.pages;
        match edit {
            CircuitEdit::AddPage { page } => add_page(pages, catalog, page).within("page"),
            CircuitEdit::SetPage { page, name, size } => set_page(pages, *page, name, *size),
            CircuitEdit::DeletePage { page } => self.delete_page(*page),
            CircuitEdit::AddComponent { component } => self.add_component(catalog, component).within("component"),
            CircuitEdit::SetDetails { component, details } => {
                self.set_details(catalog, *component, details).within("details")
            }
            CircuitEdit::SetUnits { component, units } => self.set_units(catalog, *component, units),
            CircuitEdit::SetPins { component, pins } => self.set_pins(catalog, *component, pins),
            CircuitEdit::Draw { page, wires, labels, supplies, texts } => {
                let page = position(pages, *page)?;
                page::supply_symbols(pages, catalog, supplies)?;
                page::draw(pages, page, wires)?;
                page::draw(pages, page, labels)?;
                page::draw(pages, page, supplies)?;
                page::draw(pages, page, texts)
            }
            CircuitEdit::Delete { components, wires, labels, supplies, texts } => {
                page::delete::<Wire>(pages, wires)?;
                page::delete::<Label>(pages, labels)?;
                page::delete::<Supply>(pages, supplies)?;
                page::delete::<PageText>(pages, texts)?;
                self.delete_components(components)
            }
            CircuitEdit::RenameNet { from, to, joins } => {
                nets::rename_net(&mut self.circuit, catalog, from, to, *joins)
            }
            CircuitEdit::SetSimulation { components, simulation } => {
                self.set_simulation(catalog, components, simulation.as_ref()).within("simulation")
            }
            CircuitEdit::SetTestSetup { test_setup } => simulation::set_test_setup(&mut self.circuit, test_setup),
            CircuitEdit::DeleteTestSetup { test_setup } => {
                simulation::delete_test_setup(&mut self.circuit, *test_setup)
            }
            CircuitEdit::AcceptProblem { problem } => accept(&mut self.circuit.accepted, problem),
            CircuitEdit::TakeBackAccepted { rule, items } => take_back(&mut self.circuit.accepted, rule, items),
        }
    }

    fn look_through(&mut self) {
        let components = || self.circuit.components.iter().zip(0..);
        self.by_id = components().map(|(component, place)| (component.id, place)).collect();
        self.by_reference = components().map(|(item, place)| (item.reference.to_lowercase(), place)).collect();
        self.next_numbers.clear();
    }

    fn place_of(&self, id: ComponentId) -> Result<usize, DocError> {
        self.by_id.get(&id).copied().ok_or_else(|| not_found::<Component>(id))
    }

    fn add_component(&mut self, catalog: Catalog, component: &Component) -> Check {
        check::at_most("components", self.circuit.components.len() + 1, MAX_COMPONENTS)?;
        if self.by_id.contains_key(&component.id) {
            return Err(invalid("id", format!("the component id {} is already in use", component.id)));
        }
        let symbol = catalog.symbol(component.symbol)?;
        if symbol.kind == SymbolKind::Supply {
            return Err(invalid("symbol", "is a supply symbol, which stands on a page without being a component"));
        }
        component.footprint.map_or(Ok(()), |footprint| catalog.footprint(footprint).map(drop))?;

        let mut component = component.clone();
        component.reference = self.reference(&component.reference, &symbol.prefix, None)?;
        check::component(&component, |page| self.circuit.page(page).is_some())?;
        has_units(symbol, &component.units)?;
        component.pins.keys().try_for_each(|number| has_pin(symbol, number))?;
        component.simulation.as_ref().map_or(Ok(()), |new| can_have(catalog, symbol, new)).within("simulation")?;
        let place = self.circuit.components.len();
        self.by_id.insert(component.id, place);
        self.by_reference.insert(component.reference.to_lowercase(), place);
        self.circuit.components.push(Arc::new(component));
        Ok(())
    }

    /// The reference that a component gets when it asks for this one: the first free number of its kind if it asks for
    /// none (A117). `place` is where the component is, unless it is new.
    fn reference(&mut self, wanted: &str, prefix: &str, place: Option<usize>) -> Result<String, DocError> {
        let wanted = wanted.trim();
        if wanted.is_empty() {
            let taken = &self.by_reference;
            let is_free = |number: &u32| !taken.contains_key(&format!("{prefix}{number}").to_lowercase());
            let next = self.next_numbers.entry(prefix.to_lowercase()).or_insert(1);
            let number = (*next..).find(is_free).expect("there are more numbers than components");
            *next = number;
            return Ok(format!("{prefix}{number}"));
        }
        match self.by_reference.get(&wanted.to_lowercase()) {
            Some(owner) if Some(*owner) != place => Err(DocError::ReferenceTaken { reference: wanted.to_owned() }),
            _ => Ok(wanted.to_owned()),
        }
    }

    fn set_details(&mut self, catalog: Catalog, id: ComponentId, details: &Details) -> Check {
        let place = self.place_of(id)?;
        let mut component = Component::clone(&self.circuit.components[place]);
        // One that the project has lost may stay, but not come in (A168).
        if let Some(footprint) = details.footprint.filter(|new| component.footprint != Some(*new)) {
            catalog.footprint(footprint)?;
        }
        let Details { reference, value, footprint, fitted, presence, fields } = details.clone();
        let prefix = if reference.trim().is_empty() { &catalog.symbol(component.symbol)?.prefix } else { "" };
        let reference = self.reference(&reference, prefix, Some(place))?;
        component = Component { reference, footprint, fitted, presence, fields, ..component };
        component.set_value(value, catalog);
        check::component(&component, |_| true)?;
        let before = self.circuit.components[place].reference.clone();
        self.by_reference.remove(&before.to_lowercase());
        self.by_reference.insert(component.reference.to_lowercase(), place);
        self.next_numbers.clear();
        simulation::follow_component(&mut self.circuit, &before, &component.reference);
        self.circuit.components[place] = Arc::new(component);
        Ok(())
    }

    fn set_units(&mut self, catalog: Catalog, id: ComponentId, units: &[UnitPlace]) -> Check {
        let place = self.place_of(id)?;
        let component = Component { units: units.to_vec(), ..Component::clone(&self.circuit.components[place]) };
        check::component(&component, |page| self.circuit.page(page).is_some())?;
        // A component whose symbol is lost can still be moved.
        catalog.symbol(component.symbol).map_or(Ok(()), |symbol| has_units(symbol, units))?;
        self.circuit.components[place] = Arc::new(component);
        Ok(())
    }

    fn set_pins(&mut self, catalog: Catalog, id: ComponentId, pins: &BTreeMap<String, Option<PinUse>>) -> Check {
        let place = self.place_of(id)?;
        let component = Arc::make_mut(&mut self.circuit.components[place]);
        let symbol = catalog.symbol(component.symbol)?;
        for (number, usage) in pins {
            match usage {
                Some(usage) => {
                    has_pin(symbol, number)?;
                    check::pin_use(usage).within(&format!("pins.{number}"))?;
                    component.pins.insert(number.clone(), usage.clone());
                }
                None => {
                    component.pins.remove(number);
                }
            }
        }
        check::at_most("pins of a component", component.pins.len(), MAX_PINS)
    }

    fn set_simulation(&mut self, catalog: Catalog, ids: &[ComponentId], new: Option<&ComponentSimulation>) -> Check {
        let mut new = new.cloned();
        // Whoever gives a model says that it fits the value that is there now (A456).
        if let Some(ComponentSimulation::Model { for_value, .. }) = &mut new {
            *for_value = None;
        }
        for id in ids {
            let place = self.place_of(*id)?;
            let component = Component { simulation: new.clone(), ..Component::clone(&self.circuit.components[place]) };
            check::component(&component, |_| true)?;
            new.as_ref().map_or(Ok(()), |new| can_have(catalog, catalog.symbol(component.symbol)?, new))?;
            self.circuit.components[place] = Arc::new(component);
        }
        Ok(())
    }

    fn delete_components(&mut self, ids: &[ComponentId]) -> Check {
        if ids.is_empty() {
            return Ok(());
        }
        let mut wanted: BTreeSet<ComponentId> = ids.iter().copied().collect();
        self.circuit.components.retain(|component| !wanted.remove(&component.id));
        self.look_through();
        none_left::<Component>(&wanted)
    }

    fn delete_page(&mut self, page: PageId) -> Check {
        let place = position(&self.circuit.pages, page)?;
        ensure(self.circuit.pages.len() > 1, "page", "is the only one of its circuit")?;
        self.circuit.pages.remove(place);
        let mut homeless = Vec::new();
        for component in &mut self.circuit.components {
            if component.units.iter().any(|unit| unit.page == page) {
                let component = Arc::make_mut(component);
                component.units.retain(|unit| unit.page != page);
                homeless.extend(component.units.is_empty().then_some(component.id));
            }
        }
        self.delete_components(&homeless)
    }
}

fn add_page(pages: &mut Vec<Arc<Page>>, catalog: Catalog, new: &Page) -> Check {
    check::at_most("pages", pages.len() + 1, MAX_PAGES)?;
    unused_id("id", pages, new.id)?;
    check::page(new)?;
    let supplies: Vec<_> = new.supplies.iter().map(|supply| (**supply).clone()).collect();
    page::supply_symbols(pages, catalog, &supplies)?;
    pages.push(Arc::new(new.clone()));
    Ok(())
}

fn set_page(pages: &mut [Arc<Page>], id: PageId, name: &str, size: Size) -> Check {
    check::page_title(name, size)?;
    let page = Arc::make_mut(find_mut(pages, id)?);
    page.name = name.trim().to_owned();
    page.size = size;
    Ok(())
}

fn has_units(symbol: &Symbol, places: &[UnitPlace]) -> Check {
    match places.iter().find(|place| usize::from(place.unit) > symbol.units.len()) {
        Some(place) => Err(invalid("units", format!("the symbol has no unit {}", place.unit))),
        None => Ok(()),
    }
}

/// Whether the project has the model, and both sides the pins that are to belong together.
fn can_have(catalog: Catalog, symbol: &Symbol, simulation: &ComponentSimulation) -> Check {
    let ComponentSimulation::Model { model, copies, .. } = simulation else { return Ok(()) };
    let model = catalog.simulation_model(*model)?;
    let known = model.pins();
    for (pin, number) in copies.iter().flatten() {
        ensure(known.contains(&&**pin), "copies", &format!("the simulation model {} has no pin {pin}", model.name))?;
        has_pin(symbol, number)?;
    }
    Ok(())
}

fn has_pin(symbol: &Symbol, number: &str) -> Check {
    if symbol.pins().any(|pin| pin.number == number) {
        return Ok(());
    }
    Err(DocError::NotFound { what: "pin", id: number.to_owned() })
}
