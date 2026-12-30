//! The project together with everything built from it.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_solid::BoardSolid;
use allsmith_doc_model::{
    Assembly, AssemblyId, Color, DocError, FeatureId, Instance, InstanceId, Member, Part, PartId, Project, Transform,
};
use allsmith_electronics_builder::ElectronicsState;
use allsmith_kernel_proto::Topology;
use allsmith_rebuilder::{BuiltPart, FeatureFailure, FeatureStatus, ShownBody};

use crate::{AssemblyState, BomRow, ChangedItem, ErrorCode, PartState, SessionError, electronics, solids::Solids};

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
    pub electronics: ElectronicsState,
    /// With the 3D shapes that were loaded when this version was made. `Workshop::with_loaded_shapes` adds the others.
    pub solids: Solids,
}

/// An instance that can be shown, where the joints put it.
pub(crate) struct Placed<'a> {
    pub instance: &'a Instance,
    pub shown: Shown<'a>,
    pub transform: Transform,
}

pub(crate) enum Shown<'a> {
    Part(&'a BuiltPart),
    Board(&'a BoardSolid),
}

/// A part or board with all of its instances in one assembly.
pub(crate) struct Listed<'a> {
    pub member: Member,
    pub name: &'a str,
    pub instances: Vec<InstanceId>,
}

impl Model {
    /// Of a board only the plate.
    pub fn topology(&self, member: Member) -> Result<Arc<Topology>, SessionError> {
        let board = match member {
            Member::Part(part) => return Ok(Arc::clone(&self.built_part(part)?.topology)),
            Member::Board(board) => board,
        };
        self.board(board)?;
        let no_body = |reason: &str| SessionError::new(ErrorCode::InvalidArgs, reason);
        let solid = self.built.solids.get(&board);
        let solid = solid.ok_or_else(|| no_body("a board has faces and edges only while it stands in an assembly"))?;
        solid.as_ref().map(|solid| Arc::clone(&solid.plate.topology)).map_err(|reason| no_body(reason))
    }

    pub fn bodies(&self, part: PartId) -> Result<Arc<Vec<ShownBody>>, SessionError> {
        Ok(Arc::clone(&self.built_part(part)?.bodies))
    }

    pub fn built_part(&self, part: PartId) -> Result<&BuiltPart, SessionError> {
        self.built.parts.get(&part).map(|built| &**built).ok_or_else(|| not_found("part", part))
    }

    pub fn assembly(&self, assembly: AssemblyId) -> Result<&Assembly, SessionError> {
        self.project.assembly(assembly).ok_or_else(|| not_found("assembly", assembly))
    }

    /// A board has the colours of what is on it, and none of its own.
    pub fn color_of(&self, member: Member) -> Option<Color> {
        match member {
            Member::Part(part) => self.project.part(part)?.color,
            Member::Board(_) => None,
        }
    }

    /// Leaves out instances of what was deleted, and boards that have no body.
    pub fn placed<'a>(&'a self, assembly: &'a Assembly) -> impl Iterator<Item = Placed<'a>> {
        let solved = self.built.assemblies.get(&assembly.id);
        assembly.instances.iter().filter_map(move |instance| {
            let shown = match instance.member {
                Member::Part(part) => Shown::Part(self.built.parts.get(&part)?),
                Member::Board(board) => Shown::Board(self.built.solids.get(&board)?.as_ref().ok()?),
            };
            let placement = solved.and_then(|state| state.placements.get(&instance.id));
            Some(Placed { instance, shown, transform: placement.copied().unwrap_or(instance.placement) })
        })
    }

    /// What an assembly is made of, in the order in which each part or board first appears.
    pub fn listed(&self, assembly: AssemblyId) -> Result<Vec<Listed<'_>>, SessionError> {
        let mut rows: Vec<Listed<'_>> = Vec::new();
        for instance in &self.assembly(assembly)?.instances {
            if let Some(row) = rows.iter_mut().find(|row| row.member == instance.member) {
                row.instances.push(instance.id);
            } else if let Some(name) = self.project.name_of(instance.member) {
                rows.push(Listed { member: instance.member, name, instances: vec![instance.id] });
            }
        }
        Ok(rows)
    }

    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        let rows = (1..).zip(self.listed(assembly)?).map(|(number, Listed { member, name, instances })| BomRow {
            number,
            member,
            name: name.to_owned(),
            quantity: instances.len() as u32,
        });
        Ok(rows.collect())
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
        if (&old.name, old.units, &old.numbers) != (&new.name, new.units, &new.numbers) {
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
        changed.extend(electronics::changes(before, self));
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
        strays: built.strays.clone(),
    }
}

pub(crate) fn not_found(what: &'static str, id: impl ToString) -> SessionError {
    DocError::NotFound { what, id: id.to_string() }.into()
}
