//! Parts, boards and assemblies in space.

use std::{sync::Arc, time::Instant};

use allsmith_board_solid::BoardSolid;
use allsmith_doc_model::{AssemblyId, BoardId, Command, InstanceId, Member, PartId, Transform, apply};
use allsmith_kernel_proto::Topology;
use allsmith_mesh_data::SceneBody;
use allsmith_part_templates::{BoardShape, CaseChoices, CasePlan, plan_case};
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
        let (bodies, color) = (self.bodies(part)?, self.model().color_of(Member::Part(part)));
        Ok(bodies.iter().map(|body| scene::of_part(None, body, color, &Transform::IDENTITY)).collect())
    }

    /// A board by itself, at the origin, or why it has no body. Components whose 3D shapes are still loading are boxes,
    /// and `ShapesLoaded` says when to look again.
    pub fn board_scene(&self, board: BoardId) -> Result<Result<Vec<SceneBody>, String>, SessionError> {
        let solid = self.board_in_space(board)?;
        Ok(solid.map(|solid| self.bodies_on_board(self.model(), None, &solid, &Transform::IDENTITY)))
    }

    /// A board by itself, after waiting for its copper areas and 3D shapes, but for 45 seconds at most (A528).
    pub fn loaded_board_scene(&self, board: BoardId) -> Result<Vec<SceneBody>, SessionError> {
        // Its 3D shapes are loaded while the copper areas are waited for.
        self.body_of_board(board)?;
        let until = self.deadline();
        self.settle_while(board, &|| Instant::now() < until)?;
        self.with_loaded_board(board, until, |solid| {
            Ok(self.bodies_on_board(self.model(), None, solid, &Transform::IDENTITY))
        })
    }

    /// What a case around the board will be like. Waits for its 3D shapes, but for 45 seconds at most.
    pub fn plan_case(&self, board: BoardId, choices: &CaseChoices) -> Result<CasePlan, SessionError> {
        Ok(plan_case(&self.shape_for_case(board)?, choices)?)
    }

    /// Waits like `plan_case`.
    pub(crate) fn shape_for_case(&self, board: BoardId) -> Result<BoardShape, SessionError> {
        self.with_loaded_board(board, self.deadline(), |solid| self.model().shape_for_case(solid))
    }

    /// Answers as soon as the 3D shapes on the board are there, but no later than then.
    pub(super) fn with_loaded_board<R>(
        &self,
        board: BoardId,
        until: Instant,
        answer: impl FnOnce(&BoardSolid) -> Result<R, SessionError>,
    ) -> Result<R, SessionError> {
        self.body_of_board(board)?;
        let is_waiting = || self.body_of_board(board).is_ok_and(|solid| is_loading(&solid));
        self.after_shapes(until, &is_waiting, || answer(&*self.body_of_board(board)?))
    }

    /// The components of a board by itself that have no 3D shape of their own.
    pub fn boxes_on_board(&self, board: BoardId) -> Result<Vec<BoxedComponent>, SessionError> {
        let solid = self.board_in_space(board)?;
        Ok(solid.map_or_else(|_| Vec::new(), |solid| boxes_on(&solid, None).collect()))
    }

    /// Like `board_in_space`, for whoever cannot go on without it.
    fn body_of_board(&self, board: BoardId) -> Result<Arc<BoardSolid>, SessionError> {
        self.board_in_space(board)?.map_err(|reason| SessionError::new(ErrorCode::InvalidArgs, reason))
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
        Ok(self.bodies_of(&model, model.placed(model.assembly(assembly)?)))
    }

    /// The assembly pulled apart so far, from 0 for put together to 1 for fully apart. Waits for the copper areas of its
    /// boards (A524) and for 3D shapes, but for 45 seconds at most.
    pub fn exploded_scene(&self, assembly: AssemblyId, exploded: f64) -> Result<Vec<SceneBody>, SessionError> {
        check_share(exploded)?;
        let until = self.deadline();
        for (_, board) in self.model().boards_in(assembly)? {
            self.settle_while(board.plate.board(), &|| Instant::now() < until)?;
        }
        let is_waiting = || self.shown_model().is_waiting_for_shapes(assembly);
        self.after_shapes(until, &is_waiting, || {
            let model = self.shown_model();
            let placed = model.placed(model.assembly(assembly)?);
            if exploded == 0.0 {
                return Ok(self.bodies_of(&model, placed));
            }
            let ways = self.ways_in(&model, assembly)?;
            Ok(self.bodies_of(&model, placed.map(|placed| placed.on_its_way(&ways, exploded))))
        })
    }

    fn bodies_of<'a>(&self, model: &Model, assembly: impl Iterator<Item = Placed<'a>>) -> Vec<SceneBody> {
        let mut scene = Vec::new();
        for Placed { instance, shown, transform } in assembly {
            let (instance, color) = (Some(instance.id), model.color_of(instance.member));
            match shown {
                Shown::Part(built) => {
                    scene.extend(built.bodies.iter().map(|body| scene::of_part(instance, body, color, &transform)));
                }
                Shown::Board(board) => scene.extend(self.bodies_on_board(model, instance, board, &transform)),
            }
        }
        scene
    }

    /// With its plate as it looks on the finished board.
    fn bodies_on_board(
        &self,
        model: &Model,
        instance: Option<InstanceId>,
        board: &BoardSolid,
        placement: &Transform,
    ) -> Vec<SceneBody> {
        let painted = self.session.workshop.in_space.painted(model, board);
        scene::of_board(instance, board, &painted, placement)
    }

    /// The last answer, as long as nothing has changed that it depends on.
    pub fn ways_apart(&self, assembly: AssemblyId) -> Result<Arc<WaysApart>, SessionError> {
        self.ways_in(&self.shown_model(), assembly)
    }

    pub(super) fn ways_in(&self, model: &Model, assembly: AssemblyId) -> Result<Arc<WaysApart>, SessionError> {
        self.check_may_go_on()?;
        self.session.workshop.ways.of(model, assembly)
    }

    /// The components of its boards that a simple body stands in for.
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
                solve_sketch(part, Edit { feature: sketch, placed: &placed, has_to_build: true }, &mut built)?;
            }
        }
        Ok(part_state(&built))
    }
}
