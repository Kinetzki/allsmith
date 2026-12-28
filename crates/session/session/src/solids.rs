//! Boards as bodies.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_board_solid::{BoardSolid, Shapes, Source};
use allsmith_doc_model::{BoardId, Member, Project};
use allsmith_electronics_builder::{BoardVersion, ElectronicsState};

/// The body of a board, or why it cannot have one.
pub(crate) type SolidOrReason = Result<Arc<BoardSolid>, String>;
pub(crate) type Solids = BTreeMap<BoardId, SolidOrReason>;

/// Of the boards that stand in assemblies. Any other gets its body when somebody looks at it. What did not change since
/// `previous` stays the same `Arc`.
pub(crate) fn solids(project: &Project, electronics: &ElectronicsState, shapes: &Shapes, previous: &Solids) -> Solids {
    let instances = project.assemblies.iter().flat_map(|assembly| &assembly.instances);
    let boards: BTreeSet<BoardId> = instances
        .filter_map(|instance| match instance.member {
            Member::Board(board) => Some(board),
            Member::Part(_) => None,
        })
        .collect();
    let solid = |id: BoardId| {
        let known = previous.get(&id).and_then(|known| known.as_ref().ok());
        Some((id, solid(id, electronics.boards.get(&id)?, shapes, known)))
    };
    boards.into_iter().filter_map(solid).collect()
}

/// Of one board, wherever it stands.
pub(crate) fn solid(
    id: BoardId,
    version: &BoardVersion,
    shapes: &Shapes,
    previous: Option<&Arc<BoardSolid>>,
) -> SolidOrReason {
    let state = version.state();
    let outline = version.edge().as_ref().map_err(Clone::clone)?;
    let source = Source { board: id, outline, thickness: state.board.thickness, footprints: &state.footprints };
    let solid = BoardSolid::new(source, shapes, previous.map(AsRef::as_ref)).map_err(|error| error.to_string())?;
    Ok(match previous {
        Some(previous) if is_same(previous, &solid) => Arc::clone(previous),
        _ => Arc::new(solid),
    })
}

fn is_same(old: &BoardSolid, new: &BoardSolid) -> bool {
    let mut components = old.components.iter().zip(&new.components);
    Arc::ptr_eq(&old.plate, &new.plate)
        && old.components.len() == new.components.len()
        && components.all(|(old, new)| Arc::ptr_eq(old, new))
}
