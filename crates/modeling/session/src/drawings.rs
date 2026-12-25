//! Where the drawing engine finds current geometry.

use allsmith_board_solid::{BoardSolid, Body};
use allsmith_doc_model::{ModelRef, Transform};
use allsmith_drawing_engine::{ModelSource, PlacedPart};
use allsmith_kernel_proto::Topology;

use crate::{
    bodies::within,
    model::{Model, Placed, Shown},
};

/// Dimensions end at parts and plates, not at the boxes of components.
static NOTHING: Topology = Topology { bodies: Vec::new() };

impl ModelSource for Model {
    fn placed_parts(&self, model: ModelRef) -> Result<Vec<PlacedPart<'_>>, String> {
        let parts: Vec<_> = match model {
            ModelRef::Part(id) => {
                let part = self.project.part(id).ok_or("the part was deleted")?;
                let built = self.built.parts.get(&id);
                let placed = built.and_then(|built| {
                    Some(PlacedPart {
                        instance: None,
                        name: &part.name,
                        state: built.final_state?,
                        topology: &built.topology,
                        transform: Transform::IDENTITY,
                    })
                });
                placed.into_iter().collect()
            }
            ModelRef::Assembly(id) => {
                let assembly = self.project.assembly(id).ok_or("the assembly was deleted")?;
                let mut parts = Vec::new();
                for placed in self.placed(assembly) {
                    match placed.shown {
                        Shown::Part(built) => parts.extend(built.final_state.map(|state| PlacedPart {
                            instance: Some(placed.instance.id),
                            name: &placed.instance.name,
                            state,
                            topology: &built.topology,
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
}

/// A board on a sheet (A140).
fn plate_with_boxes<'a>(placed: &Placed<'a>, board: &'a BoardSolid) -> Vec<PlacedPart<'a>> {
    let part = |state, topology, transform| PlacedPart {
        instance: Some(placed.instance.id),
        name: &placed.instance.name,
        state,
        topology,
        transform,
    };
    let boxes = board.components.iter().flat_map(|component| component.boxes());
    let boxes =
        boxes.map(|Body { solid, transform }| part(solid.state, &NOTHING, within(&placed.transform, transform)));
    std::iter::once(part(board.plate.solid.state, &*board.plate.topology, placed.transform)).chain(boxes).collect()
}
