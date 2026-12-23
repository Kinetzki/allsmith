//! Where the drawing engine finds current geometry.

use allsmith_doc_model::{ModelRef, Transform};
use allsmith_drawing_engine::{ModelSource, PlacedPart};

use crate::model::Model;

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
                let placed = self.placed(assembly).filter_map(|placed| {
                    Some(PlacedPart {
                        instance: Some(placed.instance.id),
                        name: &placed.instance.name,
                        state: placed.built.final_state?,
                        topology: &placed.built.topology,
                        transform: placed.transform,
                    })
                });
                placed.collect()
            }
        };
        if parts.is_empty() {
            return Err("the model has no geometry".to_owned());
        }
        Ok(parts)
    }
}
