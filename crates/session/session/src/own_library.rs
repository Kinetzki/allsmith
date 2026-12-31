//! Parts on their way from a project into the user's own library.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{CircuitId, ComponentId, FootprintId, Project, name_from};
use allsmith_electronics_model::{
    Component, ComponentModel, ComponentSimulation, Footprint, LibraryRef, Shelf, SimulationModel, Symbol,
};
use allsmith_kicad_format::PartModel;
use allsmith_part_library::{LibraryError, OwnPart};
use allsmith_project_store::stored_name;

use crate::{
    Actor, AddedParts, ErrorCode, ProjectPart, Session, SessionError, error_mapping::while_importing, model::not_found,
};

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
                let footprint = project.catalog().footprint(footprint)?;
                let part = OwnPart::Footprint { footprint, shapes: &self.shape_files(footprint)? };
                Ok(AddedParts { names: vec![self.library.add(part, replace)?], ..AddedParts::default() })
            }
            ProjectPart::Symbol { symbol } => {
                let symbol = project.catalog().symbol(symbol)?;
                let components = project.circuits.iter().flat_map(|circuit| &circuit.components);
                let components: Vec<_> = components.filter(|component| component.symbol == symbol.id).collect();
                let mut models = components.iter().filter_map(|component| model_of(component));
                let first = models.next();
                let models_differ = first.is_some_and(|first| models.any(|other| other != first));
                let model = first.filter(|_| !models_differ);
                let has_other_value = |component: &&Arc<Component>| component.value_of_model().is_some();
                let model_of_old_value = first.is_none() && components.iter().any(has_other_value);
                let added = self.add_symbol(project, Symbol::clone(symbol), None, model, replace)?;
                Ok(AddedParts { models_differ, model_of_old_value, ..added })
            }
            ProjectPart::Component { circuit, component } => {
                let component = component_of(project, circuit, component)?;
                let symbol = Symbol::clone(project.catalog().symbol(component.symbol)?);
                let footprint = component.footprint.map(|id| project.catalog().footprint(id)).transpose()?;
                let symbol = called_like_value(symbol, &component.value);
                let added = self.add_symbol(project, symbol, footprint, model_of(component), replace)?;
                Ok(AddedParts { model_of_old_value: component.value_of_model().is_some(), ..added })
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
            Some(ComponentSimulation::Model { model, copies, .. }) => {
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
        Ok(AddedParts { names, simulation_model: model.map(|taken| taken.model.name), ..AddedParts::default() })
    }

    /// The files of its 3D shapes that are not KiCad's, by the names of the project's copies.
    fn shape_files(&self, footprint: &Footprint) -> Result<BTreeMap<String, Vec<u8>>, SessionError> {
        let copies = shapes_from_files(footprint).filter_map(|shape| shape.copy.as_ref());
        let file = |copy: &String| Ok((copy.clone(), self.repository.read_import(copy).map_err(while_importing)?));
        copies.map(file).collect()
    }

    /// Where every project finds this footprint, and whether that is new. The own library gets those that no library
    /// has, such as most of a KiCad project, and those that somebody has given a 3D shape from a file (A661). Another one
    /// with the same name stays there as it is (A174).
    fn find_or_add(&self, project: &Project, footprint: &Arc<Footprint>) -> Result<(LibraryRef, bool), SessionError> {
        let has_its_shapes = |known: &Footprint| shapes_from_files(known).eq(shapes_from_files(footprint));
        let is_known = |name: &&LibraryRef| {
            let known = self.library.footprint(name);
            known.is_ok_and(|known| has_its_shapes(&self.as_in_project(name, known, footprint)))
        };
        if let Some(name) = footprint.source.as_ref().filter(is_known) {
            return Ok((name.clone(), false));
        }
        let shapes = self.shape_files(footprint)?;
        let mut copy = Footprint::clone(footprint);
        let mut number = 1;
        loop {
            let name = match self.library.add(OwnPart::Footprint { footprint: &copy, shapes: &shapes }, false) {
                Err(LibraryError::Exists { name }) => name,
                added => return Ok((added?, true)),
            };
            if let Ok(known) = self.library.footprint(&name) {
                let known = self.as_in_project(&name, known, footprint);
                if has_its_shapes(&known) && is_same(project, footprint, known) {
                    return Ok((name, false));
                }
            }
            number += 1;
            copy.name = format!("{}_{number}", footprint.name);
        }
    }

    /// A footprint of the library with those shapes of the project's own whose files are the same. The library can call
    /// them differently.
    fn as_in_project(&self, name: &LibraryRef, mut known: Footprint, footprint: &Footprint) -> Footprint {
        let from_files = known.models.iter_mut().filter(|shape| shape.is_from_file());
        for (shape, own) in from_files.zip(shapes_from_files(footprint)) {
            let file = self.library.shape_from_file(name, shape);
            if file.is_ok_and(|file| own.copy == Some(stored_name(&file))) {
                *shape = own.clone().placed(&shape.place());
            }
        }
        known
    }
}

/// Those of its 3D shapes that somebody has brought along and the project still has.
fn shapes_from_files(footprint: &Footprint) -> impl Iterator<Item = &ComponentModel> {
    footprint.models.iter().filter(|shape| shape.is_from_file() && shape.copy.is_some())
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

/// What says how a component behaves, if anything does. A model of an older value says it of another part (A457).
fn model_of(component: &Component) -> Option<&ComponentSimulation> {
    let is_model = |simulation: &&ComponentSimulation| simulation.model().is_some();
    component.simulation.as_ref().filter(is_model).filter(|_| component.value_of_model().is_none())
}

/// The symbol as a part of its own, because it can stand for many of them.
fn called_like_value(symbol: Symbol, value: &str) -> Symbol {
    match name_from(value).filter(|value| *value != symbol.value) {
        Some(value) => Symbol { name: value.clone(), value, ..symbol },
        None => symbol,
    }
}
