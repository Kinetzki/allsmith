use std::{cell::OnceCell, collections::BTreeMap, rc::Rc};

use allsmith_doc_model::{BodyId, BodyOperation, FeatureId, ShapeKind, ShapeRef, Sketch};
use allsmith_kernel_proto::{KernelError, Topology};
use allsmith_occt_bridge::Frame;
use allsmith_shape_refs::{RefError, resolve};

use crate::{
    error::{Result, rejected},
    named::NamedShape,
    topology,
};

#[derive(Clone)]
pub struct Body {
    pub id: BodyId,
    pub solid: NamedShape,
}

/// A solved sketch and where its plane lies.
#[derive(Clone)]
pub struct PlacedSketch {
    pub frame: Frame,
    pub sketch: Rc<Sketch>,
}

/// The solids a feature added to or removed from the part, kept for patterns and mirrors.
pub struct Tool {
    pub solids: Vec<NamedShape>,
    /// Names its target, even where the feature left that to the default.
    pub operation: BodyOperation,
}

/// A part after some of its features were built. Never changed once it is in the cache.
#[derive(Clone, Default)]
pub struct PartState {
    /// In the order they were created.
    pub bodies: Vec<Body>,
    pub sketches: BTreeMap<FeatureId, PlacedSketch>,
    pub tools: BTreeMap<FeatureId, Rc<Tool>>,
    /// What the user should know about the last feature although it could be built.
    pub remark: Option<String>,
    topology: OnceCell<Rc<Topology>>,
}

/// A face or edge of the state: its body's position, and its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub body: usize,
    pub shape: usize,
}

impl PartState {
    /// Must follow every change to the bodies: looking up a reference on the way may have
    /// described them as they were before.
    pub fn forget_topology(&mut self) {
        self.topology.take();
    }

    pub fn sketch(&self, id: FeatureId) -> Result<&PlacedSketch> {
        self.sketches.get(&id).ok_or_else(|| rejected("the sketch does not exist at this point"))
    }

    pub fn body(&self, id: BodyId) -> Result<usize> {
        let found = self.bodies.iter().position(|body| body.id == id);
        found.ok_or_else(|| rejected("the target body does not exist at this point"))
    }

    pub fn topology(&self) -> Result<Rc<Topology>> {
        if let Some(known) = self.topology.get() {
            return Ok(known.clone());
        }
        let made = Rc::new(topology::describe(&self.bodies)?);
        Ok(self.topology.get_or_init(|| made).clone())
    }

    pub fn find(&self, reference: &ShapeRef) -> Result<Found> {
        let topology = self.topology()?;
        let (mut places, mut candidates) = (Vec::new(), Vec::new());
        for (body, shapes) in topology.bodies.iter().enumerate() {
            let references: Vec<&ShapeRef> = match reference.kind {
                ShapeKind::Face => shapes.faces.iter().map(|face| &face.reference).collect(),
                ShapeKind::Edge => shapes.edges.iter().map(|edge| &edge.reference).collect(),
            };
            places.extend((0..references.len()).map(|shape| Found { body, shape }));
            candidates.extend(references);
        }
        match resolve(reference, &candidates) {
            Ok(index) => Ok(places[index]),
            Err(RefError::Lost) => Err(KernelError::RefLost { reference: reference.clone() }),
            Err(RefError::Ambiguous) => Err(KernelError::RefAmbiguous { reference: reference.clone() }),
        }
    }
}
