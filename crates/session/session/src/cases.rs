//! Cases around boards (D156).

use std::iter;

use allsmith_board_solid::{BoardSolid, Body, ComponentSolid};
use allsmith_doc_model::{
    AssemblyId, BoardId, Command, Feature, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId, JointMotion,
    Member, PartId, Project, Transform,
};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::PlacedFootprint;
use allsmith_part_templates::{BoardComponent, BoardShape, Bulk, CaseChoices, CaseParts, CasePlan, MountingHole, case};
use glam::{DAffine3, DQuat, DVec3};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    CaseRequest, ChangeOutcome, ErrorCode, Session, SessionError,
    bodies::{label, without_own_shape},
    labels::ADD_CASE,
    model::Model,
    session::logged,
    workshop::Workshop,
};

/// So that there is room for what follows the name of the board.
const LONGEST_BOARD_NAME: usize = 150;

/// Two parts around a board, and an assembly in which all three stand together.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MadeCase {
    pub outcome: ChangeOutcome,
    pub case: PartId,
    pub lid: PartId,
    pub assembly: AssemblyId,
    pub plan: CasePlan,
}

impl Session {
    pub fn make_case(&self, request: CaseRequest) -> Result<MadeCase, SessionError> {
        let CaseRequest { actor, base_revision, board, choices } = request;
        logged(actor, "make_case", || {
            drop(self.begin(actor, base_revision)?);
            // The 3D shapes are waited for while others may still change the project.
            self.view().plan_case(board, &choices)?;
            let mut writer = self.begin(actor, base_revision)?;
            let shape = self.workshop.shape_for_case(&writer.model, board)?;
            let NewCase { commands, case, lid, assembly, plan } =
                new_case(&writer.model.project, board, &shape, &choices)?;
            let outcome = self.change(&mut writer, actor, &commands, Some(ADD_CASE.to_owned()))?;
            Ok(MadeCase { outcome, case, lid, assembly, plan })
        })
    }
}

pub(crate) struct NewCase {
    pub commands: Vec<Command>,
    pub case: PartId,
    pub lid: PartId,
    pub assembly: AssemblyId,
    pub plan: CasePlan,
}

pub(crate) fn new_case(
    project: &Project,
    board: BoardId,
    shape: &BoardShape,
    choices: &CaseChoices,
) -> Result<NewCase, SessionError> {
    let begins = |number: &str, prefix: &str| number.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('_'));
    let prefix = unused("case", "", |prefix| project.numbers.iter().any(|number| begins(&number.name, prefix)));
    let parts = case(shape, choices, &prefix)?;

    let board_name = project.board(board).map_or("Board", |board| board.name.as_str());
    let board_name: String = board_name.chars().take(LONGEST_BOARD_NAME).collect();
    let part_name = |what: &str| {
        unused(&format!("{board_name} {what}"), " ", |name| project.parts.iter().any(|part| part.name == name))
    };
    let (case, lid, assembly) = (PartId::new(), PartId::new(), AssemblyId::new());
    let CaseParts { case: case_steps, lid: lid_steps, numbers, plan } = parts;

    let mut commands = vec![Command::EditNumbers { edits: numbers }];
    commands.extend(new_part(case, part_name("case"), case_steps));
    commands.extend(new_part(lid, part_name("lid"), lid_steps));
    let is_taken = |name: &str| project.assemblies.iter().any(|assembly| assembly.name == name);
    let name = unused(&format!("{board_name} in its case"), " ", is_taken);
    commands.push(Command::AddAssembly { id: assembly, name });

    let mut stand = |name: &str, member: Member, grounded: bool| {
        let id = InstanceId::new();
        let instance = Instance { id, name: name.to_owned(), member, grounded, placement: Transform::IDENTITY };
        commands.push(Command::AddInstance { assembly, instance });
        id
    };
    let case_instance = stand("Case", case.into(), true);
    let held = [
        (stand(&board_name, board.into(), false), "Board in the case"),
        (stand("Lid", lid.into(), false), "Lid on the case"),
    ];
    commands.extend(held.map(|(instance, name)| {
        let [parent, child] = [case_instance, instance].map(|instance| JointFrame { instance, at: FrameRef::Origin });
        let (id, name, flip, motion) = (JointId::new(), name.to_owned(), false, JointMotion::Rigid);
        Command::AddJoint { assembly, joint: Joint { id, name, parent, child, flip, motion } }
    }));
    Ok(NewCase { commands, case, lid, assembly, plan })
}

fn new_part(part: PartId, name: String, features: Vec<Feature>) -> impl Iterator<Item = Command> {
    let steps = features.into_iter().map(move |feature| Command::AddFeature { part, feature, after: None });
    iter::once(Command::AddPart { id: part, name }).chain(steps)
}

/// The name itself, or with the first number from 2 on that makes it one that is not taken.
fn unused(name: &str, gap: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut chosen = name.to_owned();
    for number in 2_u32.. {
        if !is_taken(&chosen) {
            break;
        }
        chosen = format!("{name}{gap}{number}");
    }
    chosen
}

impl Workshop {
    /// With the 3D shapes that are loaded by now.
    fn shape_for_case(&self, model: &Model, board: BoardId) -> Result<BoardShape, SessionError> {
        let refused = |reason| SessionError::new(ErrorCode::InvalidArgs, reason);
        let solid = self.in_space.of(model, board, self.loader.shapes())?.map_err(refused)?;
        model.shape_for_case(&solid)
    }
}

impl Model {
    /// What a case has to know of the board that has this body.
    pub fn shape_for_case(&self, solid: &BoardSolid) -> Result<BoardShape, SessionError> {
        let version = self.board_version(solid.plate.board())?;
        let refused = |reason: &String| SessionError::new(ErrorCode::InvalidArgs, reason.clone());
        let (edge, state) = (version.edge().as_ref().map_err(refused)?, version.state());
        let thickness = state.board.thickness.mm();

        let components = solid.components.iter().map(AsRef::as_ref);
        let standing: Vec<&ComponentSolid> = components.filter(|component| !is_only_a_hole(component)).collect();
        let stands = |placed: &PlacedFootprint| standing.iter().any(|component| component.owner == placed.owner);
        let holes = state.footprints.iter().filter(|placed| placed.is_placed && !stands(placed));

        let mut shape = BoardShape::new(edge, thickness);
        shape.holes.extend(holes.filter_map(|placed| hole_for_a_screw(placed)));
        shape.components = standing.into_iter().map(|component| component_for_case(component, thickness)).collect();
        Ok(shape)
    }
}

/// KiCad's footprints for screws are nothing but holes, even if somebody has put them into the bill of materials.
fn is_only_a_hole(component: &ComponentSolid) -> bool {
    component.stand_in.is_some() && component.placed().footprint.name.starts_with("MountingHole")
}

/// The one wide hole of a footprint that has nothing else, except for copper around it.
fn hole_for_a_screw(placed: &PlacedFootprint) -> Option<MountingHole> {
    let pads = &placed.footprint.pads;
    let mut holes = pads.iter().filter_map(|pad| {
        let size = pad.hole.filter(|size| size.width == size.height)?;
        MountingHole::new(label(placed), placed.frame().point(pad.at).mm(), size.width.mm())
    });
    let hole = holes.next()?;
    let mut numbers = pads.iter().map(|pad| &pad.number).filter(|number| !number.is_empty());
    let has_one_pin = numbers.next().is_none_or(|first| numbers.all(|number| number == first));
    (holes.next().is_none() && has_one_pin).then_some(hole)
}

fn component_for_case(component: &ComponentSolid, thickness: f64) -> BoardComponent {
    let placed = component.placed();
    let [x, y] = placed.at.mm();
    // Seen from the front, a plug on the back opens to the other side.
    let angle = placed.angle.degrees() + if placed.side == Side::Back { 180.0 } else { 0.0 };
    let seen = DAffine3::from_rotation_z(-angle.to_radians()) * DAffine3::from_translation(DVec3::new(-x, -y, 0.0));
    let triangles: Vec<[DVec3; 3]> = component.bodies().iter().flat_map(|body| triangles(body, seen)).collect();
    let bulk = |up: &dyn Fn(f64) -> f64| {
        Bulk::above(triangles.iter().map(|corners| corners.map(|corner| [corner.x, corner.y, up(corner.z)])))
    };
    BoardComponent {
        name: label(placed).to_owned(),
        at: [x, y],
        angle,
        above: bulk(&|z| z - thickness),
        below: bulk(&|z| -z),
        is_guess: without_own_shape(None, component).is_some_and(|found| !found.is_height_known),
    }
}

fn triangles(body: &Body, seen: DAffine3) -> impl Iterator<Item = [DVec3; 3]> {
    let (mesh, Transform { translation, rotation }) = (body.solid.shape.mesh(), body.transform);
    let turned = DQuat::from_array(rotation).normalize();
    let place = seen * DAffine3::from_rotation_translation(turned, DVec3::from_array(translation));
    let corner = move |index: u32| {
        let at = mesh.positions.as_chunks::<3>().0[index as usize];
        place.transform_point3(DVec3::from_array(at.map(f64::from)))
    };
    mesh.indices.as_chunks::<3>().0.iter().map(move |corners| corners.map(corner))
}
