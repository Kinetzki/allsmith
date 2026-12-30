//! What the boards of a project share: 3D shapes, which are loaded one after the other, boxes and simple bodies.

mod files;
mod key;
mod loading;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use allsmith_electronics_model::{BoardId, ComponentModel};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_kernel_proto::{Kernel, KernelError, StateId};
use allsmith_mesh_data::SceneShape;
use allsmith_stand_in::SimpleBody;

pub use files::ShapeFiles;
pub(crate) use key::ShapeKey;
use loading::{Content, LoadError, extent};

use crate::{
    component::stands_on_board,
    kernel::holds,
    simple::Simple,
    solid::{BoxSize, Origin, Solid},
};

/// The 3D shapes of one open project. A shape that cannot be loaded is not tried again until the project is opened
/// again (A137).
pub struct Shapes {
    kernel: Arc<dyn Kernel>,
    files: Arc<dyn ShapeFiles>,
    progress: Mutex<Progress>,
    /// Told whenever a shape stops waiting.
    changed: Condvar,
    boxes: Mutex<HashMap<BoxSize, Arc<Solid>>>,
    simple: Mutex<Vec<(SimpleBody, Simple)>>,
}

#[derive(Default)]
struct Progress {
    /// Each board that is shown, with the shapes on it.
    boards: Vec<(BoardId, HashSet<ShapeKey>)>,
    waiting: VecDeque<ShapeKey>,
    /// By the threads that are at it.
    loading: Vec<ShapeKey>,
    /// Why a shape cannot be used, if it cannot.
    done: HashMap<ShapeKey, Result<Arc<LoadedShape>, String>>,
}

/// A shape that the kernel holds, unless it was restarted since.
#[derive(Debug)]
pub(crate) struct LoadedShape {
    pub solid: Arc<Solid>,
    /// The box around it, and where its origin lies as seen from that of the shape.
    pub around: Arc<Solid>,
    pub middle: [f64; 3],
}

/// What became of the shape whose turn it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loading {
    /// None waits.
    Done,
    /// It is loaded or cannot be used, and these boards look different now.
    Changed { boards: Vec<BoardId> },
    /// No geometry worker can be started, so it waits on.
    Postponed { reason: String },
}

/// What is known about the shapes of one footprint.
#[derive(Debug, Clone)]
pub(crate) enum Found {
    /// It names none.
    Nothing,
    Loading,
    /// The first of them that cannot be used.
    Unusable {
        file: String,
        reason: String,
    },
    /// Those that are seen, each with its number among the shapes of the footprint.
    Loaded(Vec<(usize, Arc<LoadedShape>)>),
}

impl Found {
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nothing, Self::Nothing) | (Self::Loading, Self::Loading) => true,
            (Self::Unusable { file, reason }, Self::Unusable { file: other, reason: its }) => {
                file == other && reason == its
            }
            (Self::Loaded(shapes), Self::Loaded(others)) => {
                let is_same = |((index, shape), (its, other)): (&(usize, Arc<_>), &(usize, Arc<_>))| {
                    index == its && Arc::ptr_eq(shape, other)
                };
                shapes.len() == others.len() && shapes.iter().zip(others).all(is_same)
            }
            _ => false,
        }
    }
}

impl Shapes {
    pub fn new(kernel: Arc<dyn Kernel>, files: Arc<dyn ShapeFiles>) -> Self {
        let (progress, boxes, simple) = Default::default();
        Self { kernel, files, progress, changed: Condvar::new(), boxes, simple }
    }

    /// Says which boards are shown from now on. Their shapes get their turn in the order of the components, and those
    /// that only other boards need wait no longer.
    pub fn want<'a>(&self, boards: impl IntoIterator<Item = (BoardId, &'a [Arc<PlacedFootprint>])>) {
        let mut progress = self.progress();
        progress.boards.clear();
        progress.waiting.clear();
        let mut queued = HashSet::new();
        for (board, footprints) in boards {
            let models = footprints.iter().filter(|placed| stands_on_board(placed));
            let keys = models.flat_map(|placed| &placed.footprint.models).map(ShapeKey::of);
            let mut needed = HashSet::new();
            for key in keys.filter(|key| needed.insert(key.clone())).collect::<Vec<_>>() {
                let is_new = !progress.done.contains_key(&key) && !progress.loading.contains(&key);
                if is_new && queued.insert(key.clone()) {
                    progress.waiting.push_back(key);
                }
            }
            progress.boards.push((board, needed));
        }
        drop(progress);
        self.changed.notify_all();
    }

    /// Loads one shape that waits. That takes one request to the kernel, or two when its prepared form is of no use.
    /// Nothing else is kept waiting meanwhile, except for other requests to the kernel.
    pub fn load_next(&self) -> Loading {
        let Some(key) = self.take_next() else { return Loading::Done };
        let started = Instant::now();
        let loaded = self.load(&key, &*self.files);
        let failure = loaded.as_ref().err().map(ToString::to_string);
        tracing::info!(file = key.file, elapsed = ?started.elapsed(), failure, "loaded a 3D shape");

        let mut progress = self.progress();
        progress.loading.retain(|loading| *loading != key);
        let boards = progress.boards.iter().filter(|(_, needed)| needed.contains(&key)).map(|(board, _)| *board);
        let boards: Vec<BoardId> = boards.collect();
        let outcome = match loaded {
            Err(LoadError::Kernel(KernelError::Unavailable { reason })) => {
                if !boards.is_empty() {
                    progress.waiting.push_front(key);
                }
                Loading::Postponed { reason }
            }
            loaded => {
                progress.done.insert(key, loaded.map_err(|error| error.to_string()));
                Loading::Changed { boards }
            }
        };
        drop(progress);
        self.changed.notify_all();
        outcome
    }

    /// Loads a shape that is on no footprint yet, from where `files` has it. Whatever uses it afterwards has it at once.
    pub fn read(&self, shape: &ComponentModel, files: &dyn ShapeFiles) -> Result<Arc<SceneShape>, KernelError> {
        let key = ShapeKey::of(shape);
        let loaded = self.load(&key, files).map_err(|error| match error {
            LoadError::Kernel(error) => error,
            LoadError::TooSlow => KernelError::Timeout,
            other => KernelError::ImportFailed { reason: other.to_string() },
        })?;
        self.progress().done.insert(key, Ok(loaded.clone()));
        Ok(loaded.solid.shape.clone())
    }

    /// Loads a shape that is on a footprint already, unless that has been done.
    pub fn picture(&self, shape: &ComponentModel) -> Result<Arc<SceneShape>, KernelError> {
        self.read(shape, &*self.files)
    }

    /// Waits until no shape does, but not longer than `until`. Whether it came to that is the result.
    pub fn wait(&self, until: Instant) -> bool {
        let mut progress = self.progress();
        while !progress.waiting.is_empty() || !progress.loading.is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            progress = self.changed.wait_timeout(progress, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }

    /// Shapes that nobody has wanted yet count as loading. One of KiCad's that cannot be used is passed over once
    /// somebody has chosen another one, which is often why they did (A641).
    pub(crate) fn find(&self, models: &[ComponentModel]) -> Found {
        if models.is_empty() {
            return Found::Nothing;
        }
        let is_chosen = |model: &ComponentModel| model.origin.is_some();
        let has_chosen = models.iter().any(is_chosen);
        let progress = self.progress();
        let (mut loaded, mut is_loading) = (Vec::with_capacity(models.len()), false);
        for (index, model) in models.iter().enumerate() {
            match progress.done.get(&ShapeKey::of(model)) {
                Some(Ok(shape)) => loaded.push((index, shape.clone())),
                Some(Err(_)) if has_chosen && !is_chosen(model) => {}
                Some(Err(reason)) => return Found::Unusable { file: model.file.clone(), reason: reason.clone() },
                None => is_loading = true,
            }
        }
        if is_loading { Found::Loading } else { Found::Loaded(loaded) }
    }

    /// Boxes of the same size are one solid.
    pub(crate) fn cuboid(&self, size: BoxSize) -> Arc<Solid> {
        let mut boxes = self.boxes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = boxes.get(&size) {
            return known.clone();
        }
        boxes.retain(|_, solid| Arc::strong_count(solid) > 1);
        let solid = Arc::new(Solid::cuboid(size));
        boxes.insert(size, solid.clone());
        solid
    }

    /// Simple bodies that are the same share their solids.
    pub(crate) fn simple(&self, body: SimpleBody) -> Simple {
        let mut all = self.simple.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, known)) = all.iter().find(|(other, _)| *other == body) {
            return known.clone();
        }
        all.retain(|(_, simple)| Arc::strong_count(&simple.block) > 1);
        let simple = Simple::new(&body);
        all.push((body, simple.clone()));
        simple
    }

    /// Builds the solid again if the kernel has lost it.
    pub(crate) fn restore(&self, solid: &Solid) -> Result<(), KernelError> {
        if holds(&*self.kernel, solid.state)? {
            return Ok(());
        }
        match &solid.origin {
            Origin::Extruded(extrusion) => extrusion.build(&*self.kernel),
            Origin::Loaded(key) => self.load_again(key, solid.state).map_err(|error| match error {
                LoadError::Kernel(error) => error,
                other => KernelError::ImportFailed { reason: format!("{}: {other}", key.file) },
            }),
        }
    }

    fn load_again(&self, key: &ShapeKey, state: StateId) -> Result<(), LoadError> {
        let content = Content::of(key, &*self.files)?;
        if content.state != state {
            return Err(LoadError::Changed);
        }
        content.load(key, &*self.files, &*self.kernel).map(drop)
    }

    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take_next(&self) -> Option<ShapeKey> {
        let mut progress = self.progress();
        let next = progress.waiting.pop_front()?;
        progress.loading.push(next.clone());
        Some(next)
    }

    fn load(&self, key: &ShapeKey, files: &dyn ShapeFiles) -> Result<Arc<LoadedShape>, LoadError> {
        let content = Content::of(key, files)?;
        if let Some(known) = self.loaded_as(content.state) {
            return Ok(known);
        }
        let shape = content.load(key, files, &*self.kernel)?;
        let extent = extent(shape.mesh())?;
        Ok(Arc::new(LoadedShape {
            solid: Arc::new(content.solid(key, shape)),
            around: self.cuboid(extent.size),
            middle: extent.middle,
        }))
    }

    /// The same file under another name.
    fn loaded_as(&self, state: StateId) -> Option<Arc<LoadedShape>> {
        let progress = self.progress();
        progress.done.values().flatten().find(|loaded| loaded.solid.state == state).cloned()
    }
}
