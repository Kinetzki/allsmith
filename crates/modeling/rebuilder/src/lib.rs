//! Replays a part's features and records each one's status.

mod blocking;
mod failure;
mod fingerprint;
mod geometry;
mod rebuild;
mod sketches;
mod status;
mod worker;

use std::sync::Arc;

use allsmith_doc_model::{EntityId, Feature, FeatureId, FeatureKind, Part, Sketch, SketchEdit};
use allsmith_kernel_proto::{Kernel, KernelError};
pub use status::{BuiltPart, FailureCode, FeatureFailure, FeatureStatus, ReuseKeys, ShownBody};
use worker::Worker;

/// Loads the STEP files that `Imported` features refer to.
pub trait ImportSource: Send + Sync {
    fn read(&self, file: &str) -> Result<Vec<u8>, String>;
}

/// A feature being added or edited, or one whose numbers change.
#[derive(Debug, Clone, Copy)]
pub struct Edit<'a> {
    pub feature: FeatureId,
    /// Sketch points and circles that the edit gave a place or size. They keep it if the
    /// constraints allow that.
    pub placed: &'a [EntityId],
    /// Whether the change is refused if the feature cannot be built. Otherwise it is flagged.
    pub has_to_build: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RebuildError {
    /// An edited feature itself cannot be built.
    Refused(FeatureFailure),
    /// The caller did not want to go on.
    Stopped,
}

pub struct Rebuilder {
    kernel: Arc<dyn Kernel>,
    imports: Arc<dyn ImportSource>,
}

impl Rebuilder {
    pub fn new(kernel: Arc<dyn Kernel>, imports: Arc<dyn ImportSource>) -> Self {
        Self { kernel, imports }
    }

    /// Builds `part`, reusing whatever `previous` already holds.
    ///
    /// If an edited feature fails that has to build, the whole change is refused. Other failures are
    /// recorded in the result instead. `may_go_on` is asked before every feature.
    pub fn rebuild(
        &self,
        part: &Part,
        previous: Option<&BuiltPart>,
        edits: &[Edit<'_>],
        may_go_on: &dyn Fn() -> bool,
    ) -> Result<BuiltPart, RebuildError> {
        rebuild::rebuild(&self.worker(), part, previous, edits, may_go_on)
    }

    /// Builds several parts, each with what `rebuild` calls `previous`. If no worker can be
    /// started for one of them, the others do not try again: every try can take long.
    pub fn rebuild_all<'p>(
        &self,
        parts: impl IntoIterator<Item = (&'p Part, Option<&'p BuiltPart>)>,
    ) -> Result<Vec<BuiltPart>, RebuildError> {
        let worker = self.worker();
        parts.into_iter().map(|(part, previous)| rebuild::rebuild(&worker, part, previous, &[], &|| true)).collect()
    }

    /// Makes the worker hold every state of `built` again, after it lost them in a restart.
    pub fn restore(&self, part: &Part, built: &BuiltPart) -> Result<(), KernelError> {
        rebuild::restore(&self.worker(), part, built)
    }

    fn worker(&self) -> Worker<'_> {
        Worker::new(&*self.kernel, &*self.imports)
    }
}

/// Solves an edited sketch and puts the result into `built`, without building anything.
pub fn solve_sketch(part: &Part, edit: Edit<'_>, built: &mut BuiltPart) -> Result<(), FeatureFailure> {
    rebuild::solve_sketch(part, edit, built)
}

impl BuiltPart {
    /// A sketch of the document as its constraints hold it, or why it could not be built.
    pub fn solved_sketch(&self, feature: &Feature) -> Result<Sketch, String> {
        match self.statuses.get(&feature.id) {
            Some(FeatureStatus::Ok { .. }) => {}
            Some(FeatureStatus::Failed { message, .. }) => return Err(message.clone()),
            Some(FeatureStatus::Skipped { .. }) => return Err("a step before it is broken".to_owned()),
            Some(FeatureStatus::Off { because_of }) if *because_of == feature.id => {
                return Err("it is switched off".to_owned());
            }
            Some(FeatureStatus::Off { .. }) => return Err("a step before it is switched off".to_owned()),
            None => return Err("its part was not built".to_owned()),
        }
        match sketches::prepared(feature, self).kind {
            FeatureKind::Sketch { sketch } => Ok(sketch),
            _ => Err("it is not a sketch".to_owned()),
        }
    }

    /// The edits that would give a sketch of the document the positions it was solved to. The
    /// next edit then starts from what the user sees.
    pub fn settling_edits(&self, feature: &Feature) -> Vec<SketchEdit> {
        let solved = (self.sketch_points.get(&feature.id), self.sketch_radii.get(&feature.id));
        match (&feature.kind, solved) {
            (FeatureKind::Sketch { sketch }, (Some(points), Some(radii))) => sketches::settling(sketch, points, radii),
            _ => Vec::new(),
        }
    }

    /// Says that the document holds the settled sketch, so the next rebuild need not solve it.
    pub fn accept_settled(&mut self, feature: &Feature) {
        if let FeatureKind::Sketch { sketch } = &feature.kind {
            self.reuse.sketches.insert(feature.id, fingerprint::of_sketch(sketch));
        }
    }
}
