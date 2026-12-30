use std::{cell::OnceCell, collections::BTreeMap, rc::Rc};

use allsmith_doc_model::{BodyId, BodyOperation, FeatureId, ShapeKind, ShapeRef, Sketch};
use allsmith_kernel_proto::{KernelError, Topology};
use allsmith_occt_bridge::{Frame, Shape};
use allsmith_shape_refs::{RefError, resolve};

use crate::{
    error::{Attempt, Result, rejected},
    look::Look,
    named::NamedShape,
    topology,
};

#[derive(Clone)]
pub struct Body {
    pub id: BodyId,
    pub solid: NamedShape,
}

impl Body {
    /// A solid out of a file. The file never changes, so its faces are numbered.
    pub fn from_file(id: BodyId, shape: Shape) -> Self {
        let BodyId { feature, index } = id;
        let names = (0..shape.face_count()).map(|face| format!("{feature}/face/{index}/{face}")).collect();
        Self { id, solid: NamedShape { shape, names } }
    }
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

impl Tool {
    /// The body that `feature`, whose tool this is, has made or changed.
    pub fn body(&self, feature: FeatureId) -> BodyId {
        self.operation.target().unwrap_or(BodyId { feature, index: 0 })
    }
}

/// A part after some of its features were built. Never changed once it is in the cache.
#[derive(Clone, Default)]
pub struct PartState {
    /// In the order they were created.
    pub bodies: Vec<Body>,
    pub sketches: BTreeMap<FeatureId, PlacedSketch>,
    /// In the order of the features.
    pub tools: Vec<(FeatureId, Rc<Tool>)>,
    /// What the user should know about the last feature although it could be built.
    pub remark: Option<String>,
    topology: OnceCell<Rc<Topology>>,
    look: OnceCell<Rc<Look>>,
}

/// A face or edge of the state: its body's position, and its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub body: usize,
    pub shape: usize,
}

impl PartState {
    pub fn from_file(bodies: Vec<Body>, look: Look) -> Self {
        Self { bodies, look: OnceCell::from(Rc::new(look)), ..Self::default() }
    }

    /// Must follow every change to the bodies: looking up a reference on the way may have
    /// described them as they were before.
    pub fn forget_descriptions(&mut self) {
        self.topology.take();
        self.look.take();
    }

    pub fn sketch(&self, id: FeatureId) -> Result<&PlacedSketch> {
        self.sketches.get(&id).ok_or_else(|| rejected("the sketch does not exist at this point"))
    }

    pub fn body(&self, id: BodyId) -> Result<usize> {
        let found = self.bodies.iter().position(|body| body.id == id);
        found.ok_or_else(|| rejected("the target body does not exist at this point"))
    }

    pub fn topology(&self) -> Result<Rc<Topology>> {
        once(&self.topology, || topology::describe(&self.bodies))
    }

    pub fn look(&self) -> Result<Rc<Look>> {
        once(&self.look, || Look::at(&self.bodies).attempt("a body could not be meshed"))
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

fn once<T>(cell: &OnceCell<Rc<T>>, make: impl FnOnce() -> Result<T>) -> Result<Rc<T>> {
    if let Some(known) = cell.get() {
        return Ok(known.clone());
    }
    let made = Rc::new(make()?);
    Ok(cell.get_or_init(|| made).clone())
}
