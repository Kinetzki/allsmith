//! Which footprints have no 3D shape of their own, and which others have one that fits (R83, R88).

use std::collections::BTreeMap;

use allsmith_board_solid::has_simple_body;
use allsmith_doc_model::{BoardId, FootprintId};
use allsmith_electronics_model::{ComponentModel, Length, LibraryRef};
use allsmith_part_library::{PartSource, SimilarPart};
use serde::Serialize;
use ts_rs::TS;

use super::ProjectView;
use crate::{BoxedComponent, ComponentName, SessionError, bodies::without_own_shape};

/// A footprint on a board that has no 3D shape of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingShape {
    pub footprint: FootprintId,
    pub components: Vec<ComponentName>,
    pub reason: String,
    /// The shape of a similar part that is shown instead, as KiCad calls it.
    pub stands_in: Option<String>,
    /// The best first.
    pub similar: Vec<SimilarPart>,
}

/// What a footprint of the library would look like in 3D.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ShapeInSight {
    Own,
    /// That of this one stands in, because nothing but the pad below or its vias differs.
    Similar {
        name: LibraryRef,
    },
    /// A simple body, until somebody chooses one of so many similar ones, or a file.
    Missing {
        similar: usize,
    },
    /// Not even a simple body, because it is a hole, a test point or something else that is flat.
    Nothing,
}

impl ProjectView<'_> {
    /// KiCad's footprints whose 3D shapes fit on these. Those of the project's that have none are in it as well.
    pub fn similar_shapes(
        &self,
        footprints: &[FootprintId],
    ) -> Result<BTreeMap<FootprintId, Vec<SimilarPart>>, SessionError> {
        let catalog = self.model().project.catalog();
        let similar = |id: &FootprintId| Ok((*id, self.session.library.similar(catalog.footprint(*id)?)?));
        footprints.iter().map(similar).collect()
    }

    /// How high the 3D shape of a similar footprint is.
    pub fn similar_height(&self, footprint: FootprintId, like: &LibraryRef) -> Result<Length, SessionError> {
        let part = self.session.similar_part(self.model().project.catalog().footprint(footprint)?, like)?;
        self.session.workshop.loader.let_changes_go_first();
        self.session.height_of_kicads(&part.shape)
    }

    /// The footprints on a board that have no 3D shape of their own, in the order of the components. Waits until shapes
    /// are loaded, but for 45 seconds at most.
    pub fn missing_shapes(&self, board: BoardId) -> Result<Vec<MissingShape>, SessionError> {
        self.with_loaded_board(board, self.deadline(), |solid| {
            let mut missing: Vec<MissingShape> = Vec::new();
            for component in &solid.components {
                let Some(found) = without_own_shape(None, component) else { continue };
                let BoxedComponent { component: name, reason, .. } = found;
                let footprint = &component.placed().footprint;
                if let Some(known) = missing.iter_mut().find(|known| known.footprint == footprint.id) {
                    known.components.push(name);
                    continue;
                }
                missing.push(MissingShape {
                    footprint: footprint.id,
                    components: vec![name],
                    reason,
                    stands_in: footprint.similar_shape().map(|shape| shape.file.clone()),
                    similar: self.session.library.similar(footprint)?,
                });
            }
            Ok(missing)
        })
    }

    /// Before a footprint comes into the project.
    pub fn shape_in_sight(&self, name: &LibraryRef) -> Result<ShapeInSight, SessionError> {
        let library = &*self.session.library;
        let footprint = self.electronic_parts().footprint(name)?;
        let is_there = |shape: &ComponentModel| shape.origin.is_some() || library.shape(&shape.file).is_ok();
        if footprint.models.iter().any(is_there) {
            return Ok(ShapeInSight::Own);
        }
        let similar = library.similar(&footprint)?;
        Ok(match similar.first() {
            Some(best) if best.has_same_body && footprint.height.is_none() => {
                ShapeInSight::Similar { name: best.name.clone() }
            }
            None if !has_simple_body(&footprint) => ShapeInSight::Nothing,
            _ => ShapeInSight::Missing { similar: similar.len() },
        })
    }
}
