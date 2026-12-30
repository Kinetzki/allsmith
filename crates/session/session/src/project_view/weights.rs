//! What parts and assemblies weigh.

use allsmith_doc_model::{BoardId, Member, ModelRef, Part, PartId, Point3, Transform};
use allsmith_rebuilder::BuiltPart;
use glam::{DQuat, DVec3};
use serde::Serialize;
use ts_rs::TS;

use super::ProjectView;
use crate::{
    SessionError,
    model::{Placed, Shown, not_found},
};

/// Kilograms per cubic metre become grams per cubic millimetre.
const GRAMS_PER_MM3: f64 = 1e-6;

/// Of solid bodies, so a printed part with a filling is lighter (A746).
#[derive(Debug, Clone, PartialEq, Default, Serialize, TS)]
#[ts(export)]
pub struct Weight {
    pub grams: f64,
    /// Where all of it would balance. There is none if nothing is counted.
    pub center: Option<Point3>,
    /// Parts that are not counted, because nobody has said what they are made of (D150).
    pub without_material: Vec<PartId>,
    /// Boards are not counted, and neither is what lies on them (A747).
    pub boards: Vec<BoardId>,
}

impl ProjectView<'_> {
    /// Hidden parts count as well (A752).
    pub fn weight(&self, model: ModelRef) -> Result<Weight, SessionError> {
        let current = self.model();
        let part = |id: PartId| current.project.part(id).ok_or_else(|| not_found("part", id));
        let mut weight = Weight::default();
        match model {
            ModelRef::Part(id) => weight.add(part(id)?, current.built_part(id)?, &Transform::IDENTITY),
            ModelRef::Assembly(id) => {
                let assembly = current.assembly(id)?;
                for Placed { instance, shown, transform } in current.placed(assembly) {
                    if let (Member::Part(id), Shown::Part(built)) = (instance.member, shown) {
                        weight.add(part(id)?, built, &transform);
                    }
                }
                for instance in &assembly.instances {
                    if let Member::Board(board) = instance.member {
                        add_once(&mut weight.boards, board);
                    }
                }
            }
        }
        Ok(weight)
    }
}

impl Weight {
    fn add(&mut self, part: &Part, built: &BuiltPart, placement: &Transform) {
        let bodies = &built.topology.bodies;
        if bodies.is_empty() {
            return;
        }
        let Some(material) = &part.material else { return add_once(&mut self.without_material, part.id) };
        let rotation = DQuat::from_array(placement.rotation).normalize();
        for body in bodies {
            let grams = body.volume * material.density * GRAMS_PER_MM3;
            let center = rotation * DVec3::from_array(body.center) + DVec3::from_array(placement.translation);
            let around = self.center.map_or(center, DVec3::from_array);
            self.grams += grams;
            self.center = Some(around.lerp(center, grams / self.grams).to_array());
        }
    }
}

fn add_once<Id: PartialEq>(known: &mut Vec<Id>, id: Id) {
    if !known.contains(&id) {
        known.push(id);
    }
}
