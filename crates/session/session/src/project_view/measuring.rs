//! How two things lie to each other.

use std::{ptr, slice};

use allsmith_doc_model::{Assembly, AssemblyId, DocError, InstanceId, ModelRef, PartId, ShapeRef, Transform};
use allsmith_electronics_model::same_reference;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, Measurement, Piece, PlacedState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::ProjectView;
use crate::{
    BoxedComponent, ComponentName, SessionError,
    bodies::AssemblyBodies,
    model::{Model, not_found},
};

/// One of two things that are measured. In a part it is a `shape`, in an assembly whatever stands there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct MeasuredThing {
    /// Always given in an assembly, and never in a part. Of a board, only the plate is meant.
    pub instance: Option<InstanceId>,
    /// Something on the board that stands there, by its reference or by the name that scenes give it.
    pub component: Option<String>,
    /// A face or an edge of the part or of the plate. Without one, all of it is measured.
    pub shape: Option<ShapeRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct MeasuredPair {
    #[serde(flatten)]
    pub measurement: Measurement,
    /// Those of the two that were measured as a simple body, because their 3D shape cannot be used.
    pub boxes: Vec<BoxedComponent>,
}

impl MeasuredThing {
    /// Footprints without a component can share a reference. Then all of them are meant.
    fn is(&self, instance: InstanceId, component: Option<&ComponentName>) -> bool {
        let is_called = match (&self.component, component) {
            (Some(name), Some(known)) => {
                *name == known.item || (!name.is_empty() && same_reference(name, &known.reference))
            }
            (None, None) => true,
            _ => false,
        };
        is_called && self.instance == Some(instance)
    }

    fn is_boxed(&self, boxed: &BoxedComponent) -> bool {
        boxed.instance.is_some_and(|instance| self.is(instance, Some(&boxed.component)))
    }
}

/// What is known of a thing. A component can have several bodies.
struct Found<'a> {
    bodies: Vec<&'a PlacedState>,
    shape: Option<&'a ShapeRef>,
}

impl<'a> Found<'a> {
    fn in_part(body: &'a PlacedState, field: &str, thing: &'a MeasuredThing) -> Result<Self, SessionError> {
        match thing {
            MeasuredThing { instance: None, component: None, shape: Some(shape) } => {
                Ok(Self { bodies: vec![body], shape: Some(shape) })
            }
            _ => Err(refused(field, "in a part, a face or an edge is measured, so give `shape` and nothing else")),
        }
    }

    fn in_assembly(
        assembly: &Assembly,
        all: &'a AssemblyBodies,
        field: &str,
        thing: &'a MeasuredThing,
    ) -> Result<Self, SessionError> {
        let MeasuredThing { instance, component, shape } = thing;
        let instance = instance.ok_or_else(|| refused(field, "in an assembly, `instance` has to say what is meant"))?;
        if !assembly.instances.iter().any(|known| known.id == instance) {
            return Err(not_found("instance", instance));
        }
        if component.is_some() && shape.is_some() {
            return Err(refused(field, "a component is measured as a whole, so leave out `shape`"));
        }
        let bodies = all.bodies.iter().filter(|body| thing.is(body.instance, body.component.as_ref()));
        let bodies: Vec<_> = bodies.map(|body| &body.placed).collect();
        if !bodies.is_empty() {
            return Ok(Self { bodies, shape: shape.as_ref() });
        }
        let Some(name) = component else { return Err(refused(field, "it has no body")) };
        let unknown = all.unknown_heights.iter().find(|boxed| thing.is_boxed(boxed));
        Err(match unknown {
            Some(boxed) => refused(field, &format!("{}, and nobody has said how high it is", boxed.reason)),
            None => not_found("component", name),
        })
    }

    fn is_same_as(&self, other: &Self) -> bool {
        let mut bodies = self.bodies.iter().zip(&other.bodies);
        self.shape == other.shape && bodies.all(|(one, another)| ptr::eq(*one, *another))
    }

    fn pieces(&self) -> impl Iterator<Item = Piece> {
        self.bodies.iter().map(|body| Piece { item: PlacedState::clone(body), shape: self.shape.cloned() })
    }
}

impl ProjectView<'_> {
    /// As the part or the assembly stands. Components wait for their 3D shapes, but for 45 seconds at most (A180).
    pub fn measure(&self, model: ModelRef, a: &MeasuredThing, b: &MeasuredThing) -> Result<MeasuredPair, SessionError> {
        let assembly = match model {
            ModelRef::Part(part) => return self.measured_in_part(part, a, b),
            ModelRef::Assembly(assembly) => assembly,
        };
        if a.component.is_none() && b.component.is_none() {
            return self.measured_in_assembly(self.model(), assembly, a, b);
        }
        self.with_shapes(slice::from_ref(&assembly), |model| self.measured_in_assembly(model, assembly, a, b))
    }

    fn measured_in_part(
        &self,
        part: PartId,
        a: &MeasuredThing,
        b: &MeasuredThing,
    ) -> Result<MeasuredPair, SessionError> {
        let model = self.model();
        let state = model.built_part(part)?.final_state.ok_or_else(|| refused("model", "the part has no body yet"))?;
        let body = PlacedState { name: String::new(), state, transform: Transform::IDENTITY };
        let (a, b) = (Found::in_part(&body, "a", a)?, Found::in_part(&body, "b", b)?);
        Ok(MeasuredPair { measurement: self.nearest(model, &a, &b)?, boxes: Vec::new() })
    }

    fn measured_in_assembly(
        &self,
        model: &Model,
        assembly: AssemblyId,
        a: &MeasuredThing,
        b: &MeasuredThing,
    ) -> Result<MeasuredPair, SessionError> {
        let (all, assembly) = (model.assembly_bodies(assembly)?, model.assembly(assembly)?);
        let (first, second) =
            (Found::in_assembly(assembly, &all, "a", a)?, Found::in_assembly(assembly, &all, "b", b)?);
        let measurement = self.nearest(model, &first, &second)?;
        let boxes = all.boxes.iter().filter(|boxed| a.is_boxed(boxed) || b.is_boxed(boxed));
        Ok(MeasuredPair { measurement, boxes: boxes.cloned().collect() })
    }

    /// Between the bodies that are closest to each other.
    fn nearest(&self, model: &Model, a: &Found<'_>, b: &Found<'_>) -> Result<Measurement, SessionError> {
        if a.is_same_as(b) {
            return Err(refused("b", "it is the same as `a`"));
        }
        let mut nearest: Option<Measurement> = None;
        for first in a.pieces() {
            for second in b.pieces() {
                self.check_may_go_on()?;
                self.session.workshop.loader.let_changes_go_first();
                let request = KernelRequest::Measure { pieces: Box::new([first.clone(), second]) };
                let answer = self.kernel(model).call(request).map_err(|error| told(error, a))?;
                let KernelResponse::Measured(found) = answer else { return Err(KernelError::Crash.into()) };
                if found.shares_space {
                    return Ok(found);
                }
                if nearest.as_ref().is_none_or(|nearest| found.distance < nearest.distance) {
                    nearest = Some(found);
                }
            }
        }
        nearest.ok_or_else(|| KernelError::Crash.into())
    }
}

/// Also says which of the two has lost its face or edge.
fn told(error: KernelError, a: &Found<'_>) -> SessionError {
    let details = match &error {
        KernelError::RefLost { reference } | KernelError::RefAmbiguous { reference } => {
            json!({ "field": if a.shape == Some(reference) { "a" } else { "b" } })
        }
        _ => Value::Null,
    };
    SessionError::from(error).with_details(details)
}

fn refused(field: &str, reason: &str) -> SessionError {
    DocError::InvalidArgs { field: field.to_owned(), reason: reason.to_owned() }.into()
}
