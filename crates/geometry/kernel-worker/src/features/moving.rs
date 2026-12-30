//! Bodies that are moved as a whole.

use std::rc::Rc;

use allsmith_doc_model::{BodyId, BodyMotion, FeatureId, limits::MAX_BODY_COPIES};
use allsmith_occt_bridge::transformed;
use glam::{DAffine3, DVec3};

use super::pattern::placed_copy;
use crate::{
    datum,
    error::{Attempt, Rejection, Result, positive, rejected},
    named::NamedShape,
    placement::{mirror, rotation, rows},
    state::{Body, PartState, Tool},
};

pub fn motion(state: &PartState, motion: &BodyMotion) -> Result<DAffine3> {
    let motion = match motion {
        BodyMotion::Move { x, y, z } => DAffine3::from_translation(DVec3::new(*x, *y, *z)),
        BodyMotion::Turn { axis, angle } => {
            let axis = datum::axis(state, axis)?;
            rotation(axis.origin, axis.direction, *angle)
        }
        BodyMotion::Mirror { plane } => mirror(&datum::plane(state, plane)?),
        BodyMotion::Scale { factor } => {
            positive("the factor", *factor)?;
            DAffine3::from_scale(DVec3::splat(*factor))
        }
    };
    if motion.is_finite() { Ok(motion) } else { Err(rejected("the motion is not a number")) }
}

/// Moves the bodies, or leaves them and makes copies, each one motion further than the one before.
pub fn move_bodies(
    state: &mut PartState,
    feature: FeatureId,
    bodies: &[BodyId],
    motion: &DAffine3,
    copies: u32,
) -> Result<()> {
    if copies > MAX_BODY_COPIES {
        return Err(rejected(format!("a body can have at most {MAX_BODY_COPIES} copies")));
    }
    for (position, body) in (0..).zip(bodies) {
        let at = state.body(*body)?;
        let solid = state.bodies[at].solid.clone();
        if copies == 0 {
            state.bodies[at].solid = moved(&solid, motion, feature)?;
            carry_tools(state, *body, motion, feature)?;
            continue;
        }
        let mut place = *motion;
        for copy in 1..=copies {
            let prefix = format!("{feature}/copy/{copy}");
            let solid = placed_copy(&solid, &place, &prefix, "the body could not be copied")?;
            let id = BodyId { feature, index: position * MAX_BODY_COPIES + copy - 1 };
            state.bodies.push(Body { id, solid });
            place = *motion * place;
        }
    }
    Ok(())
}

/// What was added to a body or taken from it goes along, so patterns repeat it from where it is now.
fn carry_tools(state: &mut PartState, body: BodyId, motion: &DAffine3, feature: FeatureId) -> Result<()> {
    for (source, tool) in &mut state.tools {
        if tool.body(*source) == body {
            let solids = tool.solids.iter().map(|solid| moved(solid, motion, feature)).collect::<Result<_>>()?;
            *tool = Rc::new(Tool { solids, operation: tool.operation });
        }
    }
    Ok(())
}

fn moved(solid: &NamedShape, motion: &DAffine3, feature: FeatureId) -> Result<NamedShape> {
    let built = transformed(&solid.shape, &rows(motion)).attempt("the body could not be moved")?;
    Ok(NamedShape::carried(built, &feature.to_string(), &[solid]).map_err(Rejection::from)?)
}
