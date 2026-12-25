//! Footprints from the library that lies beside a project of ours.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{Footprint, FootprintId};

use super::{KicadProject, ProjectError, load::Loader};
use crate::{board::is_same, footprint, write::part_file_name};

impl<E> Loader<'_, E> {
    /// Components whose footprints are not on the board find them in the library that is called like the project. What
    /// is not there, or cannot be read, stays wanted.
    pub fn look_into_own_library(&mut self, name: &str, project: &mut KicadProject) -> Result<(), ProjectError<E>> {
        let KicadProject { circuit: Some(circuit), footprints, wanted, .. } = project else { return Ok(()) };
        let mut known: BTreeMap<String, Option<FootprintId>> = BTreeMap::new();
        for component in &mut circuit.components {
            let Some(reference) = wanted.get(&component.id).filter(|wanted| wanted.library == name) else { continue };
            let found = match known.get(&reference.name) {
                Some(found) => *found,
                None => {
                    let found = self.own_footprint(name, &reference.name)?.map(|own| shared(own, footprints));
                    known.insert(reference.name.clone(), found);
                    found
                }
            };
            if found.is_some() {
                Arc::make_mut(component).footprint = found;
                wanted.remove(&component.id);
            }
        }
        Ok(())
    }

    fn own_footprint(&mut self, library: &str, name: &str) -> Result<Option<Footprint>, ProjectError<E>> {
        let path = format!("{library}.pretty/{}.kicad_mod", part_file_name(name));
        match self.file(&path, footprint::read) {
            Err(ProjectError::Kicad(_)) => Ok(None),
            other => Ok(other?.map(|own| own.part)),
        }
    }
}

/// The same one from the board, if it is there.
fn shared(own: Footprint, footprints: &mut Vec<Footprint>) -> FootprintId {
    if let Some(known) = footprints.iter().find(|known| is_same(known, &own)) {
        return known.id;
    }
    let id = own.id;
    footprints.push(own);
    id
}
