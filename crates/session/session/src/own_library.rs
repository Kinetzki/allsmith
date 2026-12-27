//! Parts on their way from a project into the user's own library.

use std::sync::Arc;

use allsmith_doc_model::{CircuitId, ComponentId, FootprintId, Project, name_from};
use allsmith_electronics_model::{
    Component, ComponentSimulation, Footprint, LibraryRef, Shelf, SimulationModel, Symbol,
};
use allsmith_kicad_format::PartModel;
use allsmith_part_library::{LibraryError, OwnPart};

use crate::{Actor, AddedParts, ErrorCode, ProjectPart, Session, SessionError, model::not_found};

impl Session {
    /// Copies a part of the project into the user's own library, where agents replace nothing (D62).
    pub fn add_to_library(&self, actor: Actor, part: ProjectPart, replace: bool) -> Result<AddedParts, SessionError> {
        self.admission().check(actor)?;
        if replace && actor == Actor::Agent {
            return Err(SessionError::new(ErrorCode::NotAllowed, "only the user replaces parts of their own library"));
        }
        let project = &self.snapshot().project;
        match part {
            ProjectPart::Footprint { footprint } => {
                let footprint = OwnPart::Footprint(project.catalog().footprint(footprint)?);
                Ok(AddedParts { names: vec![self.library.add(footprint, replace)?], ..AddedParts::default() })
            }
            ProjectPart::Symbol { symbol } => {
                let symbol = project.catalog().symbol(symbol)?;
                let components = project.circuits.iter().flat_map(|circuit| &circuit.components);
                let mut models = components.filter(|one| one.symbol == symbol.id).filter_map(|one| model_of(one));
                let first = models.next();
                let models_differ = first.is_some_and(|first| models.any(|other| other != first));
                let model = first.filter(|_| !models_differ);
                let added = self.add_symbol(project, Symbol::clone(symbol), None, model, replace)?;
                Ok(AddedParts { models_differ, ..added })
            }
            ProjectPart::Component { circuit, component } => {
                let component = component_of(project, circuit, component)?;
                let symbol = Symbol::clone(project.catalog().symbol(component.symbol)?);
                let footprint = component.footprint.map(|id| project.catalog().footprint(id)).transpose()?;
                let symbol = called_like_value(symbol, &component.value);
                self.add_symbol(project, symbol, footprint, model_of(component), replace)
            }
        }
    }

    /// Without a `footprint`, it is the one that the symbol proposes.
    fn add_symbol(
        &self,
        project: &Project,
        symbol: Symbol,
        footprint: Option<&Arc<Footprint>>,
        simulation: Option<&ComponentSimulation>,
        replace: bool,
    ) -> Result<AddedParts, SessionError> {
        let name = LibraryRef::own(&symbol.name);
        if !replace && self.library.symbol(&name).is_ok() {
            return Err(LibraryError::Exists { name }.into());
        }
        let model = match simulation {
            Some(ComponentSimulation::Model { model, copies }) => {
                let model = SimulationModel::clone(project.catalog().simulation_model(*model)?);
                Some(PartModel { model, copies: copies.clone() })
            }
            _ => None,
        };
        let proposed =
            || project.footprints.iter().find(|known| known.source.is_some() && known.source == symbol.footprint);
        let (footprint, is_new) = match footprint.or_else(proposed) {
            Some(footprint) => {
                let (name, is_new) = self.find_or_add(project, footprint)?;
                (Some(name), is_new)
            }
            None => (symbol.footprint.clone(), false),
        };
        let symbol = Symbol { footprint, ..symbol };
        let mut names = vec![self.library.add(OwnPart::Symbol { symbol: &symbol, model: model.as_ref() }, replace)?];
        names.extend(symbol.footprint.filter(|_| is_new));
        Ok(AddedParts { names, simulation_model: model.map(|taken| taken.model.name), models_differ: false })
    }

    /// Where every project finds this footprint, and whether that is new. The own library gets those that no library
    /// has, such as most of a KiCad project. Another one with the same name stays there as it is (A174).
    fn find_or_add(&self, project: &Project, footprint: &Arc<Footprint>) -> Result<(LibraryRef, bool), SessionError> {
        if let Some(name) = footprint.source.as_ref().filter(|name| self.library.footprint(name).is_ok()) {
            return Ok((name.clone(), false));
        }
        let mut copy = Footprint::clone(footprint);
        let mut number = 1;
        loop {
            let name = match self.library.add(OwnPart::Footprint(&copy), false) {
                Err(LibraryError::Exists { name }) => name,
                added => return Ok((added?, true)),
            };
            if self.library.footprint(&name).is_ok_and(|known| is_same(project, footprint, known)) {
                return Ok((name, false));
            }
            number += 1;
            copy.name = format!("{}_{number}", footprint.name);
        }
    }
}

/// Whether a footprint of the library is the project's own, apart from what KiCad's files have no place for.
fn is_same(project: &Project, footprint: &Footprint, known: Footprint) -> bool {
    let (id, name, source) = (FootprintId::new(), footprint.name.clone(), footprint.source.clone());
    Shelf::new(project.catalog()).take_footprint(Footprint { id, name, source, ..known }).id == footprint.id
}

pub(crate) fn component_of(
    project: &Project,
    circuit: CircuitId,
    component: ComponentId,
) -> Result<&Arc<Component>, SessionError> {
    let circuit = project.circuit(circuit).ok_or_else(|| not_found("circuit", circuit))?;
    circuit.component(component).ok_or_else(|| not_found("component", component))
}

/// What says how a component behaves, if anything does.
fn model_of(component: &Component) -> Option<&ComponentSimulation> {
    component.simulation.as_ref().filter(|simulation| simulation.model().is_some())
}

/// The symbol as a part of its own, because it can stand for many of them.
fn called_like_value(symbol: Symbol, value: &str) -> Symbol {
    match name_from(value).filter(|value| *value != symbol.value) {
        Some(value) => Symbol { name: value.clone(), value, ..symbol },
        None => symbol,
    }
}
