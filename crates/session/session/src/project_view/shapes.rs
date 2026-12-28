//! Parts, boards and assemblies in space.

use std::{sync::Arc, time::Instant};

use allsmith_doc_model::{AssemblyId, BoardId, Command, Member, PartId, Transform, apply};
use allsmith_kernel_proto::Topology;
use allsmith_mesh_data::SceneBody;
use allsmith_rebuilder::{BuiltPart, Edit, ShownBody, solve_sketch};

use super::{ProjectView, scene};
use crate::{
    BomRow, BoxedComponent, ErrorCode, PartState, SessionError, WaysApart,
    bodies::{boxes_on, is_loading},
    exploded::check_share,
    model::{Model, Placed, Shown, part_state},
    solids::SolidOrReason,
    workshop::{Workshop, placed_by},
};

impl ProjectView<'_> {
    /// Of a part or of the plate of a board that stands in an assembly.
    pub fn topology(&self, of: impl Into<Member>) -> Result<Arc<Topology>, SessionError> {
        self.model().topology(of.into())
    }

    pub fn bodies(&self, part: PartId) -> Result<Arc<Vec<ShownBody>>, SessionError> {
        self.model().bodies(part)
    }

    /// Bodies ready to draw.
    pub fn part_scene(&self, part: PartId) -> Result<Vec<SceneBody>, SessionError> {
        let bodies = self.bodies(part)?;
        Ok(bodies.iter().map(|body| scene::of_part(None, body, &Transform::IDENTITY)).collect())
    }

    /// A board by itself, at the origin, or why it has no body. Components whose 3D shapes are still loading are boxes,
    /// and `ShapesLoaded` says when to look again.
    pub fn board_scene(&self, board: BoardId) -> Result<Result<Vec<SceneBody>, String>, SessionError> {
        let solid = self.board_in_space(board)?;
        Ok(solid.map(|solid| scene::of_board(None, &solid, &Transform::IDENTITY)))
    }

    /// A board by itself, after waiting for its copper areas and 3D shapes, but for 45 seconds at most (A528).
    pub fn loaded_board_scene(&self, board: BoardId) -> Result<Vec<SceneBody>, SessionError> {
        let solid = || {
            let refused = |reason| SessionError::new(ErrorCode::InvalidArgs, reason);
            self.board_in_space(board)?.map_err(refused)
        };
        // Whether it has a body at all. The question also has its 3D shapes loaded, so there is something to wait for.
        solid()?;
        let until = self.deadline();
        self.settle_while(board, &|| Instant::now() < until)?;
        let is_waiting = || solid().is_ok_and(|solid| is_loading(&solid));
        self.after_shapes(until, &is_waiting, || {
            let solid = solid()?;
            Ok(scene::of_board(None, &solid, &Transform::IDENTITY))
        })
    }

    /// The components of a board by itself that a box stands in for.
    pub fn boxes_on_board(&self, board: BoardId) -> Result<Vec<BoxedComponent>, SessionError> {
        let solid = self.board_in_space(board)?;
        Ok(solid.map_or_else(|_| Vec::new(), |solid| boxes_on(&solid, None).collect()))
    }

    /// From now on the 3D shapes of this board are loaded.
    fn board_in_space(&self, board: BoardId) -> Result<SolidOrReason, SessionError> {
        let (model, Workshop { loader, in_space, .. }) = (self.model(), &self.session.workshop);
        model.board_version(board)?;
        loader.look_at(board);
        in_space.of(model, board, loader.shapes())
    }

    /// Components whose 3D shapes are still loading are boxes, and `ShapesLoaded` says when to look again.
    pub fn assembly_scene(&self, assembly: AssemblyId) -> Result<Vec<SceneBody>, SessionError> {
        let model = self.shown_model();
        Ok(bodies_of(model.placed(model.assembly(assembly)?)))
    }

    /// The assembly pulled apart so far, from 0 for put together to 1 for fully apart. Waits for 3D shapes, but for 45
    /// seconds at most.
    pub fn exploded_scene(&self, assembly: AssemblyId, exploded: f64) -> Result<Vec<SceneBody>, SessionError> {
        check_share(exploded)?;
        self.with_shapes(&[assembly], |model| {
            let placed = model.placed(model.assembly(assembly)?);
            if exploded == 0.0 {
                return Ok(bodies_of(placed));
            }
            let ways = self.ways_in(model, assembly)?;
            Ok(bodies_of(placed.map(|placed| placed.on_its_way(&ways, exploded))))
        })
    }

    /// The last answer, as long as nothing has changed that it depends on.
    pub fn ways_apart(&self, assembly: AssemblyId) -> Result<Arc<WaysApart>, SessionError> {
        self.ways_in(&self.shown_model(), assembly)
    }

    pub(super) fn ways_in(&self, model: &Model, assembly: AssemblyId) -> Result<Arc<WaysApart>, SessionError> {
        self.check_may_go_on()?;
        self.session.workshop.ways.of(model, assembly)
    }

    /// The components of its boards that a box stands in for.
    pub fn boxed_components(&self, assembly: AssemblyId) -> Result<Vec<BoxedComponent>, SessionError> {
        self.shown_model().boxed_components(assembly)
    }

    /// One row per part or board, in the order in which they first appear. Deleted ones are left out.
    pub fn bill_of_materials(&self, assembly: AssemblyId) -> Result<Vec<BomRow>, SessionError> {
        self.model().bill_of_materials(assembly)
    }

    /// The part with its sketches as they would be after `commands`. Leaves everything built on the sketches as it is,
    /// so it can keep up with a drag.
    pub fn preview_sketches(&self, part: PartId, commands: &[Command]) -> Result<PartState, SessionError> {
        let model = self.model();
        let mut built = BuiltPart::clone(model.built_part(part)?);
        let mut project = Arc::clone(&model.project);
        for command in commands {
            let sketch = match command {
                Command::EditSketch { part: target, sketch, .. } if *target == part => *sketch,
                _ => {
                    let message = "a preview takes only edits of the part's sketches";
                    return Err(SessionError::new(ErrorCode::InvalidArgs, message));
                }
            };
            project = Arc::new(apply(&project, command)?);
            if let Some(part) = project.part(part) {
                let placed = placed_by(command);
                solve_sketch(part, Edit { feature: sketch, placed: &placed }, &mut built)?;
            }
        }
        Ok(part_state(&built))
    }
}

fn bodies_of<'a>(assembly: impl Iterator<Item = Placed<'a>>) -> Vec<SceneBody> {
    let mut scene = Vec::new();
    for Placed { instance, shown, transform } in assembly {
        match shown {
            Shown::Part(built) => {
                scene.extend(built.bodies.iter().map(|body| scene::of_part(Some(instance.id), body, &transform)));
            }
            Shown::Board(board) => scene.extend(scene::of_board(Some(instance.id), board, &transform)),
        }
    }
    scene
}
