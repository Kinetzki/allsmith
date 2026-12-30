//! Goes through the features in order and keeps the last good state.

use std::time::Instant;

use allsmith_doc_model::{EntityId, Feature, FeatureId, FeatureKind, Part, Sketch};
use allsmith_kernel_proto::{KernelError, KernelRequest, KernelResponse, StateId};
use allsmith_sketch_solver::{Edges, solve_on_edges};

use crate::{
    Edit, RebuildError,
    blocking::{Inputs, inputs},
    failure::{blocked, from_kernel, from_solver, from_strays, unexpected},
    fingerprint::{next_state, of_sketch},
    follow::{follow, followed, orphans},
    geometry::show,
    sketches::prepared,
    status::{BuiltPart, FailureCode, FeatureFailure, FeatureStatus, SolvedFrom},
    worker::{Report, Step, StepError, Worker},
};

pub(crate) fn rebuild(
    worker: &Worker<'_>,
    part: &Part,
    previous: Option<&BuiltPart>,
    edits: &[Edit<'_>],
    may_go_on: &dyn Fn() -> bool,
) -> Result<BuiltPart, RebuildError> {
    let mut known = None;
    loop {
        let previous = known.as_ref().or(previous);
        let mut run = Run { worker, previous, edits, may_go_on, built: BuiltPart::default(), steps: Vec::new() };
        if run.build(&part.features)? && run.show()? {
            return Ok(run.built);
        }
        known = Some(run.built);
    }
}

pub(crate) fn solve_sketch(part: &Part, edit: Edit<'_>, built: &mut BuiltPart) -> Result<(), FeatureFailure> {
    let id = edit.feature;
    let feature = part.features.iter().find(|feature| feature.id == id);
    if let Some(FeatureKind::Sketch { sketch }) = feature.map(|feature| &feature.kind) {
        let under_constrained = solve(id, sketch, edit.placed, &Edges::default(), built)?;
        built.statuses.insert(id, FeatureStatus::Ok { under_constrained, remark: None });
    }
    Ok(())
}

fn solve(
    id: FeatureId,
    sketch: &Sketch,
    placed: &[EntityId],
    edges: &Edges,
    built: &mut BuiltPart,
) -> Result<Vec<EntityId>, FeatureFailure> {
    let solved = solve_on_edges(sketch, placed, edges).map_err(|error| from_solver(id, &error))?;
    built.sketch_points.insert(id, solved.points);
    built.sketch_radii.insert(id, solved.circle_radii);
    Ok(solved.under_constrained)
}

/// Sends the features of `built` again, up to the last one whose state is needed. The solved sketch points are already
/// known.
pub(crate) fn restore(
    worker: &Worker<'_>,
    part: &Part,
    built: &BuiltPart,
    needed: &[StateId],
) -> Result<(), KernelError> {
    let mut input = None;
    let mut steps = Vec::new();
    for feature in &part.features {
        if let Some(output) = built.states.get(&feature.id).copied() {
            steps.push(Step { input, output, feature: prepared(feature, built) });
            input = Some(output);
        }
    }
    let last = steps.iter().rposition(|step| needed.contains(&step.output));
    worker.replay(&steps[..last.map_or(0, |last| last + 1)]).map_err(|(_, error)| match error {
        StepError::Kernel(error) => error,
        StepError::Import(reason) => KernelError::ImportFailed { reason },
    })
}

/// One way through the features. It ends early when a feature that was built, now or earlier,
/// turns out to be broken. That feature is flagged then, and the next run goes on without it.
struct Run<'a> {
    worker: &'a Worker<'a>,
    previous: Option<&'a BuiltPart>,
    edits: &'a [Edit<'a>],
    may_go_on: &'a dyn Fn() -> bool,
    built: BuiltPart,
    steps: Vec<Step>,
}

impl Run<'_> {
    /// Returns false if the run has to end early.
    fn build(&mut self, features: &[Feature]) -> Result<bool, RebuildError> {
        for (index, feature) in features.iter().enumerate() {
            self.check_stopped()?;
            let started = Instant::now();
            let result = match inputs(features, index, &self.built.statuses) {
                Inputs::Present => self.feature(feature),
                Inputs::Deleted(failure) => {
                    self.name_orphans(feature, features);
                    Err(failure)
                }
                Inputs::Off(because_of) => {
                    self.built.statuses.insert(feature.id, FeatureStatus::Off { because_of });
                    continue;
                }
                Inputs::BlockedBy(blocked_by) if self.has_to_build(feature.id) => {
                    return Err(RebuildError::Refused(blocked(feature.id, &self.built.failures[&blocked_by])));
                }
                Inputs::BlockedBy(blocked_by) => {
                    self.built.statuses.insert(feature.id, FeatureStatus::Skipped { blocked_by });
                    continue;
                }
            };
            let failure = result.as_ref().err().map(|failure| failure.code);
            tracing::debug!(feature = %feature.id, elapsed = ?started.elapsed(), ?failure, "rebuilt a feature");
            if let Err(failure) = result {
                let broken = failure.feature;
                self.record(failure)?;
                if broken != feature.id {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Fetches what the part looks like. If that fails, halving finds the feature that is to
    /// blame, since every look can take long. Returns false if the run has to end early.
    fn show(&mut self) -> Result<bool, RebuildError> {
        let mut bad = self.steps.len();
        let Err(mut failure) = self.look(bad) else { return Ok(true) };
        // The part could be shown before the change, so no feature before the first edited one is to blame.
        let edited = self.steps.iter().position(|step| self.edit_of(step.feature.id).is_some());
        let mut good = edited.unwrap_or(0);
        let mut next = edited.map_or(bad / 2, |edited| edited + 1);
        // A failure of an earlier step is that of a step which could not be built again.
        while good + 1 < bad && failure.feature == self.steps[bad - 1].feature.id {
            self.check_stopped()?;
            match self.look(next) {
                Ok(()) => good = next,
                Err(earlier) => (bad, failure) = (next, earlier),
            }
            next = good.midpoint(bad);
        }
        self.record(failure)?;
        Ok(false)
    }

    /// Fetches what the part looks like after the first `count` steps.
    fn look(&mut self, count: usize) -> Result<(), FeatureFailure> {
        show(self.worker, &self.steps[..count], self.previous, &mut self.built)
    }

    fn check_stopped(&self) -> Result<(), RebuildError> {
        if (self.may_go_on)() { Ok(()) } else { Err(RebuildError::Stopped) }
    }

    fn edit_of(&self, id: FeatureId) -> Option<&Edit<'_>> {
        self.edits.iter().find(|edit| edit.feature == id)
    }

    fn has_to_build(&self, id: FeatureId) -> bool {
        self.edit_of(id).is_some_and(|edit| edit.has_to_build)
    }

    fn feature(&mut self, feature: &Feature) -> Result<(), FeatureFailure> {
        let under_constrained = match &feature.kind {
            FeatureKind::Sketch { .. } => self.sketch(feature)?,
            _ => Vec::new(),
        };
        let feature = prepared(feature, &self.built);
        let input = self.steps.last().map(|step| step.output);
        let step = Step { input, output: next_state(input, &feature), feature };
        let remark = self.step(&step)?;
        self.built.statuses.insert(step.feature.id, FeatureStatus::Ok { under_constrained, remark });
        self.built.states.insert(step.feature.id, step.output);
        self.steps.push(step);
        Ok(())
    }

    /// Returns the remark for the user, if there is one.
    fn step(&mut self, step: &Step) -> Result<Option<String>, FeatureFailure> {
        let id = step.feature.id;
        if let Some(previous) = self.previous.filter(|previous| previous.states.get(&id) == Some(&step.output)) {
            self.built.sketch_planes.extend(previous.sketch_planes.get_key_value(&id));
            let Some(FeatureStatus::Ok { remark, .. }) = previous.statuses.get(&id) else { return Ok(None) };
            return Ok(remark.clone());
        }
        self.built.reuse.attempts.insert(id, step.output);
        if let Some(failure) = self.known_failure(id, step.output) {
            return Err(failure);
        }
        let Report { sketch_plane, remark } = self.worker.build(step, &self.steps)?;
        self.built.sketch_planes.extend(sketch_plane.map(|plane| (id, plane)));
        self.built.reuse.attempts.remove(&id);
        Ok(remark)
    }

    /// The same input fails the same way, and trying a crash or a timeout again after every
    /// edit elsewhere would be costly. Editing the feature itself, or anything before it, does
    /// try again.
    fn known_failure(&self, id: FeatureId, output: StateId) -> Option<FeatureFailure> {
        let previous = self.previous.filter(|_| self.edit_of(id).is_none())?;
        let failure = previous.failures.get(&id).filter(|_| previous.reuse.attempts.get(&id) == Some(&output))?;
        let may_have_changed = matches!(failure.code, FailureCode::KernelUnavailable | FailureCode::ImportFailed);
        (!may_have_changed).then(|| failure.clone())
    }

    /// Solves the sketch, or takes the earlier result when the drawing is the same, and the body too if edges of it are
    /// followed.
    fn sketch(&mut self, feature: &Feature) -> Result<Vec<EntityId>, FeatureFailure> {
        let FeatureKind::Sketch { sketch } = &feature.kind else { return Ok(Vec::new()) };
        let id = feature.id;
        let has_followers = sketch.followers().next().is_some();
        let body = self.steps.last().map(|step| step.output).filter(|_| has_followers);
        let from = SolvedFrom { drawn: of_sketch(sketch), body };
        self.built.reuse.sketches.insert(id, from);
        let known = self.previous.filter(|previous| previous.reuse.sketches.get(&id) == Some(&from));
        if let Some(known) = known
            && let (Some(points), Some(radii)) = (known.sketch_points.get(&id), known.sketch_radii.get(&id))
            && let Some(FeatureStatus::Ok { under_constrained, .. }) = known.statuses.get(&id)
        {
            self.built.sketch_points.insert(id, points.clone());
            self.built.sketch_radii.insert(id, radii.clone());
            return Ok(under_constrained.clone());
        }
        let edges = body.map(|state| self.edges(id, sketch, state)).transpose()?.unwrap_or_default();
        let placed = self.edits.iter().find(|edit| edit.feature == id).map_or(&[][..], |edit| edit.placed);
        solve(id, sketch, placed, &edges, &mut self.built)
    }

    /// Where the edges are that the sketch follows.
    fn edges(&mut self, id: FeatureId, sketch: &Sketch, state: StateId) -> Result<Edges, FeatureFailure> {
        let request = KernelRequest::Outline { state, plane: sketch.plane.clone(), shapes: followed(sketch) };
        let outlined = match self.worker.ask(&request, &self.steps, id)? {
            KernelResponse::Outline(rings) => rings.into_iter().flatten(),
            other => return Err(from_kernel(id, &unexpected(&other, state))),
        };
        follow(sketch, outlined).map_err(|strays| {
            self.built.strays.insert(id, strays.iter().map(|stray| stray.curve).collect());
            from_strays(id, &strays)
        })
    }

    fn name_orphans(&mut self, feature: &Feature, features: &[Feature]) {
        let FeatureKind::Sketch { sketch } = &feature.kind else { return };
        let orphans = orphans(sketch, |creator| features.iter().any(|step| step.id == *creator));
        if !orphans.is_empty() {
            self.built.strays.insert(feature.id, orphans);
        }
    }

    /// Refuses the change if the feature has to build for it, or else flags the feature.
    fn record(&mut self, failure: FeatureFailure) -> Result<(), RebuildError> {
        let id = failure.feature;
        if self.has_to_build(id) {
            return Err(RebuildError::Refused(failure));
        }
        if let Some(output) = self.built.states.remove(&id) {
            self.built.reuse.attempts.insert(id, output);
        }
        let status = FeatureStatus::Failed { code: failure.code, message: failure.message.clone() };
        self.built.statuses.insert(id, status);
        self.built.failures.insert(id, failure);
        Ok(())
    }
}
