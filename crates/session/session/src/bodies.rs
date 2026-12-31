//! What stands in an assembly, body by body, as the geometry worker needs it.

use allsmith_board_solid::{BoardSolid, Body, ComponentSolid, HeightOrigin, Reason, StandIn};
use allsmith_doc_model::{AssemblyId, Color, InstanceId, Transform};
use allsmith_electronics_model::Length;
use allsmith_electronics_state::PlacedFootprint;
use allsmith_kernel_proto::PlacedState;
use glam::{DQuat, DVec3};

use crate::{
    BoxedComponent, ComponentName, SessionError,
    model::{Model, Placed, Shown},
};

/// By how much a similar shape can miss the height that somebody has entered, in millimetres (A567).
const CLOSE: f64 = 0.25;

/// Bodies of the same component in the same instance belong together.
pub(crate) struct AssemblyBody {
    pub instance: InstanceId,
    /// `None` for a part and for the plate of a board.
    pub component: Option<ComponentName>,
    /// That of the part.
    pub color: Option<Color>,
    pub placed: PlacedState,
}

/// Everything in an assembly whose shape is known at least roughly.
#[derive(Default)]
pub(crate) struct AssemblyBodies {
    pub bodies: Vec<AssemblyBody>,
    /// Components that are left out, because nobody knows how high they are (D47).
    pub unknown_heights: Vec<BoxedComponent>,
    /// Components that are among the bodies with the 3D shape of a similar part (A570).
    pub uncertain_heights: Vec<BoxedComponent>,
    /// Components that are among the bodies as a box although they have a 3D shape.
    pub boxes: Vec<BoxedComponent>,
}

impl Model {
    pub fn assembly_bodies(&self, assembly: AssemblyId) -> Result<AssemblyBodies, SessionError> {
        let mut all = AssemblyBodies::default();
        for placed in self.placed(self.assembly(assembly)?) {
            match placed.shown {
                Shown::Part(built) => all.bodies.extend(built.final_state.map(|state| {
                    let name = placed.instance.name.clone();
                    let body = PlacedState { name, state, transform: placed.transform };
                    let color = self.color_of(placed.instance.member);
                    AssemblyBody { instance: placed.instance.id, component: None, color, placed: body }
                })),
                Shown::Board(board) => all.add_board(&placed, board),
            }
        }
        Ok(all)
    }

    /// The components of its boards that have no 3D shape of their own.
    pub fn boxed_components(&self, assembly: AssemblyId) -> Result<Vec<BoxedComponent>, SessionError> {
        let boards = self.boards_in(assembly)?;
        Ok(boards.flat_map(|(instance, board)| boxes_on(board, Some(instance))).collect())
    }

    /// Those that have a body.
    pub fn boards_in(
        &self,
        assembly: AssemblyId,
    ) -> Result<impl Iterator<Item = (InstanceId, &BoardSolid)>, SessionError> {
        let placed = self.placed(self.assembly(assembly)?);
        Ok(placed.filter_map(|placed| match placed.shown {
            Shown::Part(_) => None,
            Shown::Board(board) => Some((placed.instance.id, board)),
        }))
    }

    /// Whether a simple body stands in for some of its components only because their 3D shapes are not loaded yet.
    pub fn is_waiting_for_shapes(&self, assembly: AssemblyId) -> bool {
        let Some(assembly) = self.project.assembly(assembly) else { return false };
        self.placed(assembly).any(|placed| match placed.shown {
            Shown::Part(_) => false,
            Shown::Board(board) => is_loading(board),
        })
    }
}

impl AssemblyBodies {
    fn add_board(&mut self, placed: &Placed<'_>, board: &BoardSolid) {
        let (instance, own_name) = (placed.instance.id, &placed.instance.name);
        let state = board.plate.solid.state;
        let plate = PlacedState { name: own_name.clone(), state, transform: placed.transform };
        self.bodies.push(AssemblyBody { instance, component: None, color: None, placed: plate });
        for component in &board.components {
            if let Some(stand_in) = &component.stand_in {
                let boxed = || boxed_component(Some(instance), component, stand_in);
                if !stand_in.is_height_known() {
                    self.unknown_heights.push(boxed());
                    continue;
                }
                if stand_in.reason != Reason::NoShape {
                    self.boxes.push(boxed());
                }
            }
            self.uncertain_heights.extend(with_similar_shape(Some(instance), component));
            let name = format!("{own_name}/{}", label(component.placed()));
            for Body { solid, transform } in component.bodies() {
                let transform = within(&placed.transform, transform);
                let placed = PlacedState { name: name.clone(), state: solid.state, transform };
                self.bodies.push(AssemblyBody { instance, component: Some(name_of(component)), color: None, placed });
            }
        }
    }
}

/// Whether a simple body stands in for some of its components only because their 3D shapes are not loaded yet.
pub(crate) fn is_loading(board: &BoardSolid) -> bool {
    let mut stand_ins = board.components.iter().filter_map(|component| component.stand_in.as_ref());
    stand_ins.any(|stand_in| stand_in.reason == Reason::Loading)
}

/// The components that have no 3D shape of their own.
pub(crate) fn boxes_on(board: &BoardSolid, instance: Option<InstanceId>) -> impl Iterator<Item = BoxedComponent> {
    board.components.iter().filter_map(move |component| without_own_shape(instance, component))
}

pub(crate) fn without_own_shape(instance: Option<InstanceId>, component: &ComponentSolid) -> Option<BoxedComponent> {
    match &component.stand_in {
        Some(stand_in) => Some(boxed_component(instance, component, stand_in)),
        None => with_similar_shape(instance, component),
    }
}

/// Once somebody has entered how high the component is, the shape counts like its own, unless it misses that height.
fn with_similar_shape(instance: Option<InstanceId>, component: &ComponentSolid) -> Option<BoxedComponent> {
    let footprint = &component.placed().footprint;
    footprint.similar_shape()?;
    let height = component.height_of_shapes()?;
    let reason = match footprint.height {
        None => "the 3D shape of a similar part stands in for it".to_owned(),
        Some(entered) if is_close(entered, height) => return None,
        Some(_) => format!("the 3D shape of a similar part stands in for it, which is {:.2} mm high", height.mm()),
    };
    Some(BoxedComponent {
        instance,
        component: name_of(component),
        reason,
        is_loading: false,
        is_height_known: footprint.height.is_some(),
        usual_height: footprint.height.is_none().then_some(height),
        is_similar: true,
    })
}

/// Whether a shape is as high as somebody has entered (A567).
pub(crate) fn is_close(entered: Length, height: Length) -> bool {
    (entered.mm() - height.mm()).abs() <= CLOSE
}

fn boxed_component(instance: Option<InstanceId>, component: &ComponentSolid, stand_in: &StandIn) -> BoxedComponent {
    let reason = match &stand_in.reason {
        Reason::NoShape => "its footprint has no 3D shape".to_owned(),
        Reason::Loading => "its 3D shape is still loading".to_owned(),
        Reason::Unusable { file, reason } => format!("its 3D shape {file} cannot be used: {reason}"),
    };
    BoxedComponent {
        instance,
        component: name_of(component),
        reason,
        is_loading: stand_in.reason == Reason::Loading,
        is_height_known: stand_in.is_height_known(),
        usual_height: (stand_in.height.origin == HeightOrigin::Usual).then_some(stand_in.height.length),
        is_similar: false,
    }
}

fn name_of(component: &ComponentSolid) -> ComponentName {
    ComponentName { item: component.owner.to_string(), reference: component.placed().reference.clone() }
}

/// What people call it. Not everything that lies on a board has a reference.
pub(crate) fn label(placed: &PlacedFootprint) -> &str {
    if placed.reference.is_empty() { &placed.footprint.name } else { &placed.reference }
}

/// Where something stands whose place is given in the space of something else.
pub(crate) fn within(outer: &Transform, inner: &Transform) -> Transform {
    let turned = DQuat::from_array(outer.rotation).normalize();
    let at = DVec3::from_array(outer.translation) + turned * DVec3::from_array(inner.translation);
    let rotation = (turned * DQuat::from_array(inner.rotation)).normalize();
    Transform { translation: at.to_array(), rotation: rotation.to_array() }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_1_SQRT_2;

    use super::*;

    #[test]
    fn a_place_within_another_turns_with_it() {
        let quarter = [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2];
        let outer = Transform { translation: [100.0, 0.0, 5.0], rotation: quarter };
        let inner = Transform { translation: [10.0, 0.0, 1.0], rotation: quarter };
        let Transform { translation, rotation } = within(&outer, &inner);
        let is_near = |found: &[f64], expected: &[f64]| found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(is_near(&translation, &[100.0, 10.0, 6.0]), "{translation:?}");
        assert!(is_near(&rotation, &[0.0, 0.0, 1.0, 0.0]), "{rotation:?}");
        assert_eq!(within(&Transform::IDENTITY, &inner).translation, inner.translation);
    }
}
