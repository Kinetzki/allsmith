//! A kernel that answers from memory with boxes.

use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use allsmith_doc_model::{Feature, FeatureId};
use allsmith_kernel_proto::{
    ExchangeFormat, Kernel, KernelError, KernelRequest, KernelResponse, Overlap, PlacedState, ProjectedView, StateId,
    Topology, ViewRequest,
};

use super::{fake_block::Block, fake_part::FakePart};

/// Every solid is a box: the bounds of its sketch, extruded. Names of faces and edges look like
/// the real worker's, and the same requests always give the same answers.
///
/// Like the real worker it holds states in memory only, and forgets them all when it crashes,
/// times out or is restarted.
#[derive(Default)]
pub struct FakeKernel(Mutex<State>);

/// Long enough for any test, but an end for one that would hang.
const PATIENCE: Duration = Duration::from_secs(20);

/// A build that waits, from `FakeKernel::hold_next_build`.
pub struct HeldBuild {
    reached: Receiver<()>,
    go_on: Sender<()>,
}

impl HeldBuild {
    /// Returns once the build has begun.
    pub fn wait(&self) {
        self.reached.recv_timeout(PATIENCE).expect("nothing was built");
    }

    pub fn release(self) {
        self.go_on.send(()).expect("the build waits");
    }
}

#[derive(Default)]
struct State {
    parts: HashMap<StateId, FakePart>,
    broken: BTreeMap<FeatureId, KernelError>,
    next: Option<KernelError>,
    hold: Option<(Sender<()>, Receiver<()>)>,
    built: Vec<FeatureId>,
    calls: usize,
}

impl FakeKernel {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every build of `feature` fail until `repair`.
    pub fn fail(&self, feature: FeatureId, error: KernelError) {
        self.state().broken.insert(feature, error);
    }

    pub fn repair(&self, feature: FeatureId) {
        self.state().broken.remove(&feature);
    }

    /// Makes only the next call fail, whatever it asks.
    pub fn fail_next(&self, error: KernelError) {
        self.state().next = Some(error);
    }

    /// Makes the next build wait, so that a test can do something meanwhile.
    pub fn hold_next_build(&self) -> HeldBuild {
        let (reach, reached) = channel();
        let (go_on, may_go_on) = channel();
        self.state().hold = Some((reach, may_go_on));
        HeldBuild { reached, go_on }
    }

    pub fn restart(&self) {
        self.state().parts.clear();
    }

    /// Calls of any kind since the last `reset_counts`.
    pub fn calls(&self) -> usize {
        self.state().calls
    }

    /// The features that were sent to be built since the last `reset_counts`, in order.
    pub fn built(&self) -> Vec<FeatureId> {
        self.state().built.clone()
    }

    pub fn reset_counts(&self) {
        let mut state = self.state();
        state.calls = 0;
        state.built.clear();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kernel for FakeKernel {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        if matches!(request, KernelRequest::Build { .. }) {
            let hold = self.state().hold.take();
            if let Some((reach, may_go_on)) = hold {
                reach.send(()).expect("the test waits");
                may_go_on.recv_timeout(PATIENCE).expect("the test lets it go on");
            }
        }
        let mut state = self.state();
        state.calls += 1;
        let result = match state.next.take() {
            Some(error) => Err(error),
            None => state.answer(request),
        };
        if matches!(result, Err(KernelError::Crash | KernelError::Timeout)) {
            state.parts.clear();
        }
        result
    }
}

impl State {
    fn answer(&mut self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        Ok(match request {
            KernelRequest::Ping => KernelResponse::Pong,
            KernelRequest::Build { input, output, feature, import } => {
                self.build(input, output, &feature, import.as_deref())?
            }
            KernelRequest::Tessellate { state, .. } => {
                KernelResponse::Meshes(self.part(state)?.blocks.iter().map(Block::mesh).collect())
            }
            KernelRequest::Topology { state } => KernelResponse::Topology(Topology {
                bodies: self.part(state)?.blocks.iter().map(Block::topology).collect(),
            }),
            KernelRequest::Interference { items } => KernelResponse::Overlaps(self.overlaps(&items)?),
            KernelRequest::ProjectView { items, view } => KernelResponse::View(self.outlines(&items, &view)?),
            KernelRequest::Export { items, format } => KernelResponse::File(self.listing(&items, format)?),
        })
    }

    fn part(&self, state: StateId) -> Result<&FakePart, KernelError> {
        self.parts.get(&state).ok_or(KernelError::UnknownState)
    }

    fn build(
        &mut self,
        input: Option<StateId>,
        output: StateId,
        feature: &Feature,
        import: Option<&[u8]>,
    ) -> Result<KernelResponse, KernelError> {
        self.built.push(feature.id);
        let mut part = input.map(|state| self.part(state).cloned()).transpose()?.unwrap_or_default();
        if let Some(error) = self.broken.get(&feature.id) {
            return Err(error.clone());
        }
        part.add(feature, import)?;
        let sketch_plane = part.sketch_plane(feature.id);
        self.parts.insert(output, part);
        Ok(KernelResponse::Built { sketch_plane, remark: None })
    }

    fn placed_blocks(&self, item: &PlacedState) -> Result<Vec<Block>, KernelError> {
        Ok(self.part(item.state)?.blocks.iter().map(|block| block.placed(&item.transform)).collect())
    }

    /// Compares the boxes around the placed bodies, so rotated ones come out too large.
    fn overlaps(&self, items: &[PlacedState]) -> Result<Vec<Overlap>, KernelError> {
        let placed = items.iter().map(|item| self.placed_blocks(item)).collect::<Result<Vec<_>, _>>()?;
        let mut found = Vec::new();
        for b in 0..placed.len() {
            for a in 0..b {
                let pairs = placed[a].iter().flat_map(|first| placed[b].iter().map(move |second| (first, second)));
                let volume: f64 = pairs.map(|(first, second)| first.shared_volume(second)).sum();
                if volume > 0.0 {
                    found.push(Overlap { a: a as u32, b: b as u32, volume });
                }
            }
        }
        Ok(found)
    }

    fn outlines(&self, items: &[PlacedState], view: &ViewRequest) -> Result<ProjectedView, KernelError> {
        let mut projected = ProjectedView::default();
        for item in items {
            let outlines = self.placed_blocks(item)?.into_iter().map(|block| block.outline(view));
            for outline in outlines {
                if view.section.is_some() {
                    projected.cut_faces.push(vec![outline.clone()]);
                }
                projected.visible.push(outline);
            }
        }
        Ok(projected)
    }

    fn listing(&self, items: &[PlacedState], format: ExchangeFormat) -> Result<Vec<u8>, KernelError> {
        let mut text = format!("fake {format:?}\n");
        for item in items {
            for block in self.placed_blocks(item)? {
                // Writing to a string cannot fail.
                let _ = writeln!(text, "{} {:?} {:?}", item.name, block.min.to_array(), block.max.to_array());
            }
        }
        Ok(text.into_bytes())
    }
}
