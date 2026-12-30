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

use allsmith_doc_model::{Feature, FeatureId, Point2};
use allsmith_mesh_data::Mesh;

use super::{
    fake_block::Block,
    fake_measure::{Thing, measure, nearest, shared_volume},
    fake_outline::{borders, outline},
    fake_part::{FakePart, block_of_file},
};
use crate::{
    ColoredState, ExchangeFormat, Kernel, KernelError, KernelRequest, KernelResponse, Measurement, Near, NotDrawn,
    Overlap, Piece, PlacedState, ProjectedView, ShapeFile, StateId, Topology, ViewRequest,
};

/// Every solid is a box: the bounds of its sketch, extruded. Names of faces and edges look like
/// the real worker's, and the same requests always give the same answers.
///
/// Like the real worker it holds states in memory only, and forgets them all when it crashes,
/// times out or is restarted.
#[derive(Default)]
pub struct FakeKernel(Mutex<State>);

/// Long enough for any test, but an end for one that would hang.
const PATIENCE: Duration = Duration::from_secs(20);

/// Comes before the file in the prepared form of a component's shape.
const PREPARED: &[u8] = b"prepared ";
/// A component whose file starts like this cannot be read.
const BROKEN: &[u8] = b"broken";
const GREY: [u8; 3] = [153; 3];
/// What is closer than this touches.
const TOUCHING: f64 = 1e-3;

/// A request that waits, from `FakeKernel::hold_next_build` and the like.
pub struct HeldCall {
    reached: Receiver<()>,
    go_on: Sender<()>,
}

impl HeldCall {
    /// Returns once the request has arrived.
    pub fn wait(&self) {
        self.reached.recv_timeout(PATIENCE).expect("nothing was asked");
    }

    pub fn release(self) {
        self.go_on.send(()).expect("the request waits");
    }
}

/// The other end of a `HeldCall`.
struct Hold {
    is_meant: fn(&KernelRequest) -> bool,
    reach: Sender<()>,
    may_go_on: Receiver<()>,
}

#[derive(Default)]
struct State {
    parts: HashMap<StateId, FakePart>,
    broken: BTreeMap<FeatureId, KernelError>,
    spoiled: BTreeMap<String, NotDrawn>,
    next: Option<KernelError>,
    hold: Option<Hold>,
    built: Vec<FeatureId>,
    calls: usize,
    portion: Option<u64>,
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

    /// Makes it impossible to draw the edge with this name in a plane.
    pub fn spoil(&self, edge: &str, reason: NotDrawn) {
        self.state().spoiled.insert(edge.to_owned(), reason);
    }

    /// Makes only the next call fail, whatever it asks.
    pub fn fail_next(&self, error: KernelError) {
        self.state().next = Some(error);
    }

    /// Makes the next build wait, so that a test can do something meanwhile.
    pub fn hold_next_build(&self) -> HeldCall {
        self.hold(|request| matches!(request, KernelRequest::Build { .. }))
    }

    /// The same for the next 3D shape of a component.
    pub fn hold_next_shape(&self) -> HeldCall {
        self.hold(|request| matches!(request, KernelRequest::LoadShape { .. }))
    }

    /// The same for the next question about interference.
    pub fn hold_next_comparison(&self) -> HeldCall {
        self.hold(|request| matches!(request, KernelRequest::Interference { .. }))
    }

    /// The same for the next file of a model.
    pub fn hold_next_export(&self) -> HeldCall {
        self.hold(|request| matches!(request, KernelRequest::Export { .. }))
    }

    fn hold(&self, is_meant: fn(&KernelRequest) -> bool) -> HeldCall {
        let (reach, reached) = channel();
        let (go_on, may_go_on) = channel();
        self.state().hold = Some(Hold { is_meant, reach, may_go_on });
        HeldCall { reached, go_on }
    }

    /// Makes every answer about interference stop after so many pairs. With 0 it never gets on.
    pub fn compare_in_portions(&self, pairs: u64) {
        self.state().portion = Some(pairs);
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
        let hold = self.state().hold.take_if(|hold| (hold.is_meant)(&request));
        if let Some(Hold { reach, may_go_on, .. }) = hold {
            reach.send(()).expect("the test waits");
            may_go_on.recv_timeout(PATIENCE).expect("the test lets it go on");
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
            KernelRequest::LoadShape { output, shape } => self.load(output, &shape)?,
            KernelRequest::Tessellate { state, .. } => {
                KernelResponse::Meshes(self.part(state)?.blocks.iter().map(Block::mesh).collect())
            }
            KernelRequest::Topology { state } => KernelResponse::Topology(Topology {
                bodies: self.part(state)?.blocks.iter().map(Block::topology).collect(),
            }),
            KernelRequest::Outline { state, plane, shapes } => {
                KernelResponse::Outline(outline(self.part(state)?, &plane, &shapes, &self.spoiled)?)
            }
            KernelRequest::Borders { state, face, .. } => KernelResponse::Borders(borders(self.part(state)?, &face)?),
            KernelRequest::Interference { items, groups, gap, from } => self.overlaps(&items, &groups, gap, from)?,
            KernelRequest::Measure { pieces } => KernelResponse::Measured(self.measured(&pieces)?),
            KernelRequest::ProjectView { items, view } => KernelResponse::View(self.outlines(&items, &view)?),
            KernelRequest::Sightings { items, groups, view } => {
                KernelResponse::Sightings(self.middles(&items, &groups, &view)?)
            }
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

    /// Whatever the scale, the shape is the box that an imported part would be.
    fn load(&mut self, output: StateId, shape: &ShapeFile) -> Result<KernelResponse, KernelError> {
        let (file, is_prepared) = match shape {
            ShapeFile::Step { file, .. } => (file.as_slice(), false),
            ShapeFile::Prepared(form) => (form.strip_prefix(PREPARED).unwrap_or(BROKEN), true),
        };
        if file.starts_with(BROKEN) {
            return Err(KernelError::ImportFailed { reason: "the file is broken".to_owned() });
        }
        let block = block_of_file(FeatureId(Default::default()), file)?;
        let mesh = Mesh { edge_positions: Vec::new(), edges: Vec::new(), ..block.mesh().mesh };
        let colors = vec![GREY; mesh.faces.len()];
        let mut part = FakePart::default();
        part.blocks.push(block);
        self.parts.insert(output, part);
        let prepared = (!is_prepared).then(|| [PREPARED, file].concat());
        Ok(KernelResponse::Shape { mesh, colors, prepared, left_out: 0 })
    }

    fn placed_blocks(&self, item: &PlacedState) -> Result<Vec<Block>, KernelError> {
        Ok(self.part(item.state)?.blocks.iter().map(|block| block.placed(&item.transform)).collect())
    }

    /// Compares the boxes around the placed bodies, so rotated ones come out too large.
    fn overlaps(
        &self,
        items: &[PlacedState],
        groups: &[u32],
        gap: f64,
        from: u64,
    ) -> Result<KernelResponse, KernelError> {
        if groups.len() != items.len() {
            return Err(KernelError::Rejected { reason: "every item needs a group".to_owned() });
        }
        let placed = items.iter().map(|item| self.placed_blocks(item)).collect::<Result<Vec<_>, _>>()?;
        let pairs = (0..placed.len()).flat_map(|b| (0..b).map(move |a| (a, b)));
        let (mut found, mut near) = (Vec::new(), Vec::new());
        for (number, (a, b)) in (0..).zip(pairs).skip(from as usize) {
            if self.portion.is_some_and(|portion| number - from >= portion) {
                return Ok(KernelResponse::Overlaps { found, near, next: Some(number) });
            }
            if groups[a] == groups[b] {
                continue;
            }
            let (first, second) = (&placed[a], &placed[b]);
            let (a, b, volume) = (a as u32, b as u32, shared_volume(first, second));
            if volume > 0.0 {
                found.push(Overlap { a, b, volume });
            } else if let Some((distance, points)) = nearest(first, second)
                && (TOUCHING..gap).contains(&distance)
            {
                near.push(Near { a, b, distance, points });
            }
        }
        Ok(KernelResponse::Overlaps { found, near, next: None })
    }

    fn measured(&self, pieces: &[Piece; 2]) -> Result<Measurement, KernelError> {
        let [first, second] = pieces
            .each_ref()
            .map(|Piece { item, shape }| Thing::new(&self.part(item.state)?.blocks, &item.transform, shape.as_ref()));
        measure(&first?, &second?)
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

    /// Of the boxes in each group. Here nothing hides anything else.
    fn middles(
        &self,
        items: &[PlacedState],
        groups: &[u32],
        view: &ViewRequest,
    ) -> Result<Vec<Vec<Point2>>, KernelError> {
        let count = groups.iter().max().map_or(0, |last| *last as usize + 1);
        let mut found = vec![Vec::new(); count];
        for (item, group) in items.iter().zip(groups) {
            let outlines = self.placed_blocks(item)?.into_iter().map(|block| block.outline(view));
            found[*group as usize]
                .extend(outlines.map(|corners| [0, 1].map(|axis| (corners[0][axis] + corners[2][axis]) / 2.0)));
        }
        Ok(found)
    }

    fn listing(&self, items: &[ColoredState], format: ExchangeFormat) -> Result<Vec<u8>, KernelError> {
        let mut text = format!("fake {format:?}\n");
        for ColoredState { item, color } in items {
            let color = color.filter(|_| format == ExchangeFormat::Step).map(|color| format!(" {color}"));
            for block in self.placed_blocks(item)? {
                let (min, max, color) = (block.min.to_array(), block.max.to_array(), color.as_deref().unwrap_or(""));
                // Writing to a string cannot fail.
                let _ = writeln!(text, "{} {min:?} {max:?}{color}", item.name);
            }
        }
        Ok(text.into_bytes())
    }
}
