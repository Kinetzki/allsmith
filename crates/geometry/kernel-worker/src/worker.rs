use std::rc::Rc;

use allsmith_doc_model::Feature;
use allsmith_kernel_proto::{
    ExchangeFormat, KernelError, KernelRequest, KernelResponse, ShapeFile, SketchPlane, StateId,
};

use crate::{
    cache::StateCache,
    component,
    error::Result,
    export, features, interference,
    measure::{Thing, measure},
    mesh,
    outline::{borders, outline},
    state::{PartState, PlacedSketch},
    view,
};

/// Enough for the finished parts of a large assembly, and once more for the steps before them.
const MAX_STATES: usize = 1000;
/// A face takes a few kilobytes, so these stay within a few hundred megabytes.
const MAX_INTERMEDIATE_FACES: usize = 100_000;

/// Executes requests one at a time and remembers the parts it built.
pub struct Worker {
    states: StateCache,
}

impl Default for Worker {
    fn default() -> Self {
        Self::with_capacity(MAX_STATES)
    }
}

impl Worker {
    /// Remembers at most `states` finished parts and as many intermediate steps.
    pub fn with_capacity(states: usize) -> Self {
        Self { states: StateCache::new(states, MAX_INTERMEDIATE_FACES) }
    }

    pub fn handle(&mut self, request: KernelRequest) -> Result<KernelResponse> {
        match request {
            KernelRequest::Ping => Ok(KernelResponse::Pong),
            KernelRequest::Build { input, output, feature, import } => {
                self.build(input, output, &feature, import.as_deref())
            }
            KernelRequest::LoadShape { output, shape } => self.load(output, &shape),
            KernelRequest::Tessellate { state, tolerance } => {
                Ok(KernelResponse::Meshes(mesh::bodies(&self.state(state)?.bodies, tolerance)?))
            }
            KernelRequest::Topology { state } => {
                Ok(KernelResponse::Topology((*self.state(state)?.topology()?).clone()))
            }
            KernelRequest::Outline { state, plane, shapes } => {
                Ok(KernelResponse::Outline(outline(&*self.state(state)?, &plane, &shapes)?))
            }
            KernelRequest::Borders { state, face, within } => {
                Ok(KernelResponse::Borders(borders(&*self.state(state)?, &face, within)?))
            }
            KernelRequest::Interference { items, groups, gap, from } => {
                interference::overlaps(&self.placed(&items)?, &groups, gap, from, interference::PATIENCE)
            }
            KernelRequest::Measure { pieces } => {
                let [first, second] =
                    pieces.each_ref().map(|piece| Thing::new(self.place(&piece.item)?, piece.shape.as_ref()));
                Ok(KernelResponse::Measured(measure(&first?, &second?)?))
            }
            KernelRequest::ProjectView { items, view } => {
                let items = self.placed(&items)?;
                Ok(KernelResponse::View(view::project(&items, &view)?))
            }
            KernelRequest::Sightings { items, groups, view } => {
                Ok(KernelResponse::Sightings(view::sightings(&self.placed(&items)?, &groups, &view)?))
            }
            KernelRequest::Export { items, format } => {
                let (items, colors): (Vec<_>, Vec<_>) = items.into_iter().map(|part| (part.item, part.color)).unzip();
                let items = self.placed(&items)?;
                Ok(KernelResponse::File(match format {
                    ExchangeFormat::Step => export::step(&items, &colors)?,
                    ExchangeFormat::Stl => export::stl(&items)?,
                }))
            }
        }
    }

    fn build(
        &mut self,
        input: Option<StateId>,
        output: StateId,
        feature: &Feature,
        import: Option<&[u8]>,
    ) -> Result<KernelResponse> {
        // The same id always means the same geometry, so nothing has to be built twice.
        let state = match self.states.get(output) {
            Some(known) => known,
            None => {
                let input = input.map_or_else(|| Ok(Rc::default()), |id| self.state(id))?;
                Rc::new(features::build(&input, feature, import)?)
            }
        };
        self.states.insert(input, output, state.clone());
        let sketch_plane = state.sketches.get(&feature.id).map(|PlacedSketch { frame, .. }| SketchPlane {
            origin: frame.origin,
            x_direction: frame.x_direction,
            normal: frame.normal,
        });
        Ok(KernelResponse::Built { sketch_plane, remark: state.remark.clone() })
    }

    fn load(&mut self, output: StateId, file: &ShapeFile) -> Result<KernelResponse> {
        let (state, response) = component::load(output, file)?;
        self.states.insert(None, output, Rc::new(state));
        Ok(response)
    }

    pub(crate) fn state(&mut self, id: StateId) -> Result<Rc<PartState>> {
        self.states.get(id).ok_or(KernelError::UnknownState)
    }
}
