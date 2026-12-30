//! Carries out steps on a copy of a circuit.

mod captions;
mod components;
mod connect;
mod deleting;
mod drawing;
mod duplicating;
mod moves;
mod picked;
mod renumbering;
mod simulating;

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{Command, DocError, Project};
use allsmith_electronics_model::{
    Circuit, CircuitEdit, Component, ComponentId, NetName, Page, PageId, apply::CircuitEditor,
};
use allsmith_electronics_state::Netlist;

use crate::{
    CircuitStep, DraftError, MAX_STEPS, Parts,
    copies::Copies,
    error::invalid,
    field::{Field, Fields},
    log::Log,
    nets::Nets,
    pins::unit_of,
    placing::{self, Wish},
    touch::What,
};

pub struct Draft<'a, P: Parts> {
    before: &'a Circuit,
    nets: Nets<'a>,
    copies: Copies<'a, P>,
    /// Holds the circuit as the steps have left it so far.
    editor: CircuitEditor,
    log: Log,
    fields: Fields,
    /// Of new components that find themselves a place when all steps are done.
    wishes: BTreeMap<ComponentId, Wish>,
}

impl<'a, P: Parts> Draft<'a, P> {
    pub fn new(project: &Project, circuit: &'a Circuit, nets: &'a Netlist, parts: &'a P) -> Self {
        Self {
            before: circuit,
            nets: Nets::new(nets),
            copies: Copies::new(project, parts),
            editor: CircuitEditor::new(circuit.clone()),
            log: Log::default(),
            fields: Fields::default(),
            wishes: BTreeMap::new(),
        }
    }

    pub fn carry_out(&mut self, steps: &[CircuitStep]) -> Result<(), DraftError<P::Error>> {
        if steps.len() > MAX_STEPS {
            return Err(DocError::LimitReached { what: "edits in one change", limit: MAX_STEPS }.into());
        }
        for (path, step) in items("edits".to_owned(), steps)? {
            self.step(&path, step)?;
        }
        Ok(())
    }

    fn step(&mut self, path: &str, step: &CircuitStep) -> Result<(), DraftError<P::Error>> {
        match step {
            CircuitStep::AddComponents { components } => {
                for (path, component) in items(format!("{path}.components"), components)? {
                    self.add_component(&path, component)?;
                }
            }
            CircuitStep::ChangeComponent(change) => self.change_component(path, change)?,
            CircuitStep::DeleteComponents { components } => self.delete_components(path, components)?,
            CircuitStep::Place { component, unit, page, at, turn, mirrored } => {
                self.place(
                    path,
                    component,
                    *unit,
                    moves::Place { page: *page, at: *at, turn: *turn, mirrored: *mirrored },
                )?;
            }
            CircuitStep::Move { items, by, turn, mirrored, around } => {
                self.move_items(path, items, moves::shift(path, *by, *turn, *mirrored, *around)?)?;
            }
            CircuitStep::Duplicate { items, by, turn, mirrored, around, page } => {
                let goal =
                    duplicating::Goal { page: *page, by: *by, turn: *turn, mirrored: *mirrored, around: *around };
                self.duplicate(path, items, &goal)?;
            }
            CircuitStep::Renumber { order, components } => self.renumber(path, *order, components.as_deref())?,
            CircuitStep::PlaceText { component, unit, which, at, turn, hidden, reset } => {
                let to = captions::Place { at: *at, turn: *turn, hidden: *hidden, reset: *reset };
                self.place_text(path, component, *unit, *which, &to)?;
            }
            CircuitStep::Connect { net, pins } => {
                let net_path = format!("{path}.net");
                for (path, pin) in items(format!("{path}.pins"), pins)? {
                    self.connect(&path, pin, &net_path, net)?;
                }
            }
            CircuitStep::Disconnect { pins } => {
                for (path, pin) in items(format!("{path}.pins"), pins)? {
                    self.disconnect(&path, pin)?;
                }
            }
            CircuitStep::LeaveOpen { pins } => {
                for (path, pin) in items(format!("{path}.pins"), pins)? {
                    self.leave_open(&path, pin)?;
                }
            }
            CircuitStep::RenameNet { from, to, joins } => self.rename_net(path, from, to, *joins)?,
            CircuitStep::AddPage { name, size } => self.add_page(path, name.as_deref(), *size)?,
            CircuitStep::ChangePage { page, name, size } => self.change_page(path, *page, name.as_deref(), *size)?,
            CircuitStep::DeletePage { page } => self.delete_page(path, *page)?,
            CircuitStep::AddWires { page, wires } => self.add_wires(path, *page, wires)?,
            CircuitStep::AddLabels { page, labels } => self.add_labels(path, *page, labels)?,
            CircuitStep::AddSupplies { page, supplies } => self.add_supplies(path, *page, supplies)?,
            CircuitStep::AddTexts { page, texts } => self.add_texts(path, *page, texts)?,
            CircuitStep::Delete { items } => self.delete_items(path, items)?,
            CircuitStep::SetTestSetup { id, name, setup } => self.set_test_setup(path, *id, name, setup)?,
            CircuitStep::DeleteTestSetup { id } => self.edit(CircuitEdit::DeleteTestSetup { test_setup: *id })?,
            CircuitStep::SetSimulation { components, simulation } => {
                self.set_simulation(path, components, *simulation)?;
            }
        }
        Ok(())
    }

    fn edit(&mut self, edit: CircuitEdit) -> Result<(), DocError> {
        let is_noted = self.log.concerns(&edit, self.editor.circuit());
        self.editor.carry_out(self.copies.catalog(), &edit)?;
        self.fields.follow(&edit, &self.editor, self.copies.catalog());
        if is_noted {
            self.log.note(edit, &self.editor);
        }
        Ok(())
    }

    /// By its id or its reference.
    fn component(&self, name: &str) -> Result<&Arc<Component>, DocError> {
        let by_id = name.parse().ok().and_then(|id| self.editor.component(id));
        let found = by_id.or_else(|| self.editor.by_reference(name));
        found.ok_or_else(|| DocError::NotFound { what: "component", id: name.to_owned() })
    }

    fn page(&self, path: &str, id: PageId) -> Result<&Arc<Page>, DocError> {
        let page = self.editor.circuit().page(id);
        page.ok_or_else(|| invalid(format!("{path}.page"), "is not a page of this circuit"))
    }

    fn field(&mut self, page: PageId) -> Option<&mut Field> {
        let circuit = self.editor.circuit();
        Some(self.fields.on(circuit.page(page)?, circuit, self.copies.catalog()))
    }

    /// What people call something on a page.
    fn called(&self, what: What) -> String {
        let circuit = self.editor.circuit();
        let mut pages = circuit.pages.iter();
        let shown = |net: Option<&NetName>| net.map_or_else(String::new, NetName::to_string);
        match what {
            What::Wire(id) => {
                let wire = pages.find_map(|page| page.wires.iter().find(|wire| wire.id == id));
                wire.map_or("a wire".to_owned(), |wire| format!("the wire from {:?} to {:?}", wire.from, wire.to))
            }
            What::Label(id) => {
                let label = pages.find_map(|page| page.labels.iter().find(|label| label.id == id));
                format!("the name {} on the page", shown(label.map(|label| &label.net)))
            }
            What::Supply { id, .. } => {
                let supply = pages.find_map(|page| page.supplies.iter().find(|supply| supply.id == id));
                format!("the supply symbol {}", shown(supply.map(|supply| &supply.net)))
            }
            What::Pin { component, unit, pin } => {
                let component = self.editor.component(component);
                let symbol = component.and_then(|it| self.copies.catalog().symbol(it.symbol).ok());
                let pin = symbol.and_then(|symbol| unit_of(symbol, unit)?.pins.get(pin));
                let reference = component.map_or("", |component| &component.reference);
                format!("{reference}.{}", pin.map_or("", |pin| &pin.number))
            }
        }
    }

    /// What does the same to the project. Nothing if the steps have changed nothing.
    pub fn commands(mut self) -> Result<Vec<Command>, DocError> {
        let circuit = self.editor.circuit();
        let places = placing::places(circuit, self.copies.catalog(), self.nets.before(), &self.wishes);
        for page in places.pages {
            self.edit(CircuitEdit::AddPage { page: Arc::unwrap_or_clone(page) })?;
        }
        let mut circuit = self.editor.into_circuit();
        for (index, place) in places.units {
            if let Some(component) = circuit.components.get_mut(index) {
                Arc::make_mut(component).units.push(place);
            }
        }
        if circuit == *self.before {
            return Ok(Vec::new());
        }
        let edits = self.log.edits(self.before, &circuit);
        let mut commands = self.copies.commands(&edits);
        commands.push(Command::EditCircuit { circuit: self.before.id, edits });
        Ok(commands)
    }
}

/// The items of a list that must not be empty, each with the path that errors name.
fn items<T>(list: String, items: &[T]) -> Result<impl Iterator<Item = (String, &T)>, DocError> {
    if items.is_empty() {
        return Err(invalid(list, "must not be empty"));
    }
    Ok(items.iter().enumerate().map(move |(index, item)| (format!("{list}[{index}]"), item)))
}
