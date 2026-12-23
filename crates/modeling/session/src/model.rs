//! The project together with everything built from it.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{Assembly, AssemblyId, DocError, FeatureId, Instance, Part, PartId, Project, Transform};
use allsmith_kernel_proto::{BodyMesh, PlacedState, Topology};
use allsmith_rebuilder::{BuiltPart, FeatureFailure, FeatureStatus};

use crate::{AssemblyState, BomRow, ChangedItem, PartState, SessionError};

/// Immutable once made. Unchanged parts are shared between versions, so keeping old versions
/// for undo is cheap.
#[derive(Debug, Clone)]
pub(crate) struct Model {
    pub project: Arc<Project>,
    pub built: Built,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Built {
    pub parts: BTreeMap<PartId, Arc<BuiltPart>>,
    pub assemblies: BTreeMap<AssemblyId, Arc<AssemblyState>>,
}

/// An instance whose part exists, where the joints put it.
pub(crate) struct Placed<'a> {
    pub instance: &'a Instance,
    pub built: &'a BuiltPart,
    pub transform: Transform,
}

impl Placed<'_> {
    /// `None` while the part has no geometry.
    pub fn state(&self) -> Option<PlacedState> {
        let name = self.instance.name.clone();
        self.built.final_state.map(|state| PlacedState { name, state, transform: self.transform })
    }
}

impl Model {
    pub fn topology(&self, part: PartId) -> Result<Arc<Topology>, SessionError> {
        Ok(Arc::clone(&self.built_part(part)?.topology))
    }

    pub fn meshes(&self, part: PartId) -> Result<Arc<Vec<BodyMesh>>, SessionError> {
        Ok(Arc::clone(&self.built_part(part)?.meshes))
    }

    pub fn built_part(&self, part: PartId) -> Result<&BuiltPart, SessionError> {
        self.built.parts.get(&part).map(|built| &**built).ok_or_else(|| not_found("part", part))
    }

    pub fn assembly(&self, assembly: AssemblyId) -> Result<&Assembly, SessionError> {
        self.project.assembly(assembly).ok_or_else(|| not_found("assembly", assembly))
    }

    /// Leaves out instances of deleted parts.
    pub fn placed<'a>(&'a self, assembly: &'a Assembly) -> impl Iterator<Item = Placed<'a>> {
        let solved = self.built.assemblies.get(&assembly.id);
        assembly.instances.iter().filter_map(move |instance| {
            let built = self.built.parts.get(&instance.part)?;
            let placement = solved.and_then(|state| state.placements.get(&instance.id));
            Some(Placed { instance, built, transform: placement.copied().unwrap_or(instance.placement) })
        })
    }

    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        let mut rows: Vec<BomRow> = Vec::new();
        for instance in &self.assembly(assembly)?.instances {
            if let Some(row) = rows.iter_mut().find(|row| row.part == instance.part) {
                row.quantity += 1;
            } else if let Some(part) = self.project.part(instance.part) {
                rows.push(BomRow { part: part.id, name: part.name.clone(), quantity: 1 });
            }
        }
        Ok(rows)
    }

    /// Every part with its geometry, in document order.
    pub fn parts(&self) -> impl Iterator<Item = (&Part, &Arc<BuiltPart>)> {
        self.project.parts.iter().filter_map(|part| Some((part, self.built.parts.get(&part.id)?)))
    }

    pub fn failures(&self) -> Vec<FeatureFailure> {
        let features = self.parts().flat_map(|(part, built)| part.features.iter().map(move |feature| (feature, built)));
        features.filter_map(|(feature, built)| built.failures.get(&feature.id).cloned()).collect()
    }

    pub fn skipped(&self) -> Vec<FeatureId> {
        let features = self.parts().flat_map(|(part, built)| part.features.iter().map(move |feature| (feature, built)));
        let is_skipped = |built: &BuiltPart, id| matches!(built.statuses.get(id), Some(FeatureStatus::Skipped { .. }));
        features.filter(|(feature, built)| is_skipped(built, &feature.id)).map(|(feature, _)| feature.id).collect()
    }

    /// Whether the documents and what came of every step are equal.
    pub fn is_same_as(&self, other: &Self) -> bool {
        let is_built_alike = |(id, built): (&PartId, &Arc<BuiltPart>)| {
            let known = other.built.parts.get(id);
            known.is_some_and(|known| built.final_state == known.final_state && built.statuses == known.statuses)
        };
        self.project == other.project && self.built.parts.iter().all(is_built_alike)
    }

    /// What differs from `before`, including things that exist on one side only.
    pub fn changes_since(&self, before: &Self) -> Vec<ChangedItem> {
        let mut changed = Vec::new();
        let (old, new) = (&*before.project, &*self.project);
        if (&old.name, old.units) != (&new.name, new.units) {
            changed.push(ChangedItem::Project);
        }
        let same_part = |id: PartId| {
            let same_build = match (before.built.parts.get(&id), self.built.parts.get(&id)) {
                (Some(old), Some(new)) => Arc::ptr_eq(old, new),
                (old, new) => old.is_none() && new.is_none(),
            };
            same_build && old.part(id) == new.part(id)
        };
        let same_assembly = |id: AssemblyId| {
            before.built.assemblies.get(&id) == self.built.assemblies.get(&id) && old.assembly(id) == new.assembly(id)
        };
        let parts = old.parts.iter().chain(&new.parts).map(|part| part.id);
        changed.extend(parts.filter(|id| !same_part(*id)).map(ChangedItem::Part));
        let assemblies = old.assemblies.iter().chain(&new.assemblies).map(|assembly| assembly.id);
        changed.extend(assemblies.filter(|id| !same_assembly(*id)).map(ChangedItem::Assembly));
        let drawings = old.drawings.iter().chain(&new.drawings).map(|drawing| drawing.id);
        changed.extend(drawings.filter(|id| old.drawing(*id) != new.drawing(*id)).map(ChangedItem::Drawing));
        changed.sort_unstable();
        changed.dedup();
        changed
    }
}

pub(crate) fn part_state(built: &BuiltPart) -> PartState {
    PartState {
        features: built.statuses.clone(),
        bodies: built.topology.bodies.iter().map(|body| body.body).collect(),
        sketch_points: built.sketch_points.clone(),
        sketch_radii: built.sketch_radii.clone(),
        sketch_planes: built.sketch_planes.clone(),
    }
}

pub(crate) fn not_found(what: &'static str, id: impl ToString) -> SessionError {
    DocError::NotFound { what, id: id.to_string() }.into()
}
