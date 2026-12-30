//! Where the drawing engine finds current geometry.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_board_solid::{BoardSolid, Body};
use allsmith_doc_model::{AssemblyId, Feature, Member, ModelRef, Project, Transform};
use allsmith_drawing_engine::{ListedPart, ModelSource, PlacedPart};
use allsmith_kernel_proto::Topology;

use crate::{
    WaysApart,
    bodies::within,
    model::{Model, Placed, Shown},
};

/// Dimensions end at parts and plates, not at the boxes of components.
static NOTHING: Topology = Topology { bodies: Vec::new() };

/// What the views of a drawing show.
pub(crate) struct Models<'a> {
    pub model: &'a Model,
    /// Of the assemblies that a view shows pulled apart.
    pub ways: BTreeMap<AssemblyId, Arc<WaysApart>>,
}

impl ModelSource for Models<'_> {
    fn placed_parts(&self, model: ModelRef, exploded: f64) -> Result<Vec<PlacedPart<'_>>, String> {
        let Model { project, built, .. } = self.model;
        let parts: Vec<_> = match model {
            ModelRef::Part(id) => {
                let part = project.part(id).ok_or("the part was deleted")?;
                let built = built.parts.get(&id);
                let placed = built.and_then(|built| {
                    Some(PlacedPart {
                        instance: None,
                        name: &part.name,
                        state: built.final_state?,
                        topology: &built.topology,
                        features: &part.features,
                        transform: Transform::IDENTITY,
                    })
                });
                placed.into_iter().collect()
            }
            ModelRef::Assembly(id) => {
                let assembly = project.assembly(id).ok_or("the assembly was deleted")?;
                let ways = self.ways.get(&id).cloned().unwrap_or_default();
                let mut parts = Vec::new();
                for placed in self.model.placed(assembly).map(|placed| placed.on_its_way(&ways, exploded)) {
                    match placed.shown {
                        Shown::Part(built) => parts.extend(built.final_state.map(|state| PlacedPart {
                            instance: Some(placed.instance.id),
                            name: &placed.instance.name,
                            state,
                            topology: &built.topology,
                            features: features_of(project, placed.instance.member),
                            transform: placed.transform,
                        })),
                        Shown::Board(board) => parts.extend(plate_with_boxes(&placed, board)),
                    }
                }
                parts
            }
        };
        if parts.is_empty() {
            return Err("the model has no geometry".to_owned());
        }
        Ok(parts)
    }

    fn listed_parts(&self, assembly: AssemblyId) -> Result<Vec<ListedPart>, String> {
        let rows = self.model.listed(assembly).map_err(|_| "the assembly was deleted")?;
        let material = |member: Member| match member {
            Member::Part(part) => self.model.project.part(part)?.material.as_ref(),
            Member::Board(_) => None,
        };
        let listed = rows.into_iter().map(|row| ListedPart {
            name: row.name.to_owned(),
            material: material(row.member).map_or_else(String::new, |material| material.name.clone()),
            instances: row.instances,
        });
        Ok(listed.collect())
    }
}

fn features_of(project: &Project, member: Member) -> &[Feature] {
    match member {
        Member::Part(id) => project.part(id).map_or(&[], |part| &part.features),
        Member::Board(_) => &[],
    }
}

/// A board on a sheet (A140).
fn plate_with_boxes<'a>(placed: &Placed<'a>, board: &'a BoardSolid) -> Vec<PlacedPart<'a>> {
    let part = |state, topology, transform| PlacedPart {
        instance: Some(placed.instance.id),
        name: &placed.instance.name,
        state,
        topology,
        features: &[],
        transform,
    };
    let boxes = board.components.iter().flat_map(|component| component.boxes());
    let boxes =
        boxes.map(|Body { solid, transform }| part(solid.state, &NOTHING, within(&placed.transform, transform)));
    std::iter::once(part(board.plate.solid.state, &*board.plate.topology, placed.transform)).chain(boxes).collect()
}
