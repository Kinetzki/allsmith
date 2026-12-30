//! Parts made of boxes, rebuilt on a fake kernel.
#![allow(dead_code)]

use std::{collections::BTreeMap, sync::Arc};

pub use allsmith_doc_model::testing::{extrude, sketch};
use allsmith_doc_model::{Feature, FeatureId, FeatureKind, Part, PartId, PlaneRef, ShapeKind, ShapeRef};
use allsmith_kernel_proto::testing::FakeKernel;
use allsmith_rebuilder::{BuiltPart, Edit, FeatureFailure, FeatureStatus, ImportSource, RebuildError, Rebuilder};

struct Imports(BTreeMap<String, Vec<u8>>);

impl ImportSource for Imports {
    fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        self.0.get(file).cloned().ok_or_else(|| format!("{file} is missing"))
    }
}

pub struct Rig {
    pub kernel: Arc<FakeKernel>,
    pub rebuilder: Rebuilder,
}

impl Rig {
    /// `base.step` is the only stored import.
    pub fn new() -> Self {
        let kernel = Arc::new(FakeKernel::new());
        let imports = Imports(BTreeMap::from([("base.step".to_owned(), b"solid".to_vec())]));
        Self { rebuilder: Rebuilder::new(kernel.clone(), Arc::new(imports)), kernel }
    }

    pub fn build(&self, part: &Part) -> BuiltPart {
        self.rebuild(part, None, None).unwrap()
    }

    pub fn rebuild(
        &self,
        part: &Part,
        before: Option<&BuiltPart>,
        changed: Option<FeatureId>,
    ) -> Result<BuiltPart, FeatureFailure> {
        rebuild(&self.rebuilder, part, before, changed)
    }

    /// Rebuilds after `changed` was edited, and also returns which features were sent.
    pub fn edit(
        &self,
        part: &Part,
        before: &BuiltPart,
        changed: FeatureId,
    ) -> (Result<BuiltPart, FeatureFailure>, Vec<FeatureId>) {
        self.kernel.reset_counts();
        let result = self.rebuild(part, Some(before), Some(changed));
        (result, self.kernel.built())
    }

    /// The same for several steps at once, each with whether it has to build.
    pub fn edit_all(
        &self,
        part: &Part,
        before: &BuiltPart,
        changed: &[(FeatureId, bool)],
    ) -> (Result<BuiltPart, FeatureFailure>, Vec<FeatureId>) {
        self.kernel.reset_counts();
        let edit = |&(feature, has_to_build)| Edit { feature, placed: &[], has_to_build };
        let edits: Vec<Edit<'_>> = changed.iter().map(edit).collect();
        let result = self.rebuilder.rebuild(part, Some(before), &edits, &|| true).map_err(refusal);
        (result, self.kernel.built())
    }
}

pub fn rebuild(
    rebuilder: &Rebuilder,
    part: &Part,
    before: Option<&BuiltPart>,
    changed: Option<FeatureId>,
) -> Result<BuiltPart, FeatureFailure> {
    let edit = changed.map(|feature| Edit { feature, placed: &[], has_to_build: true });
    rebuilder.rebuild(part, before, edit.as_slice(), &|| true).map_err(refusal)
}

fn refusal(error: RebuildError) -> FeatureFailure {
    match error {
        RebuildError::Refused(failure) => failure,
        RebuildError::Stopped => panic!("nobody stopped it"),
    }
}

pub fn part(features: impl IntoIterator<Item = Feature>) -> Part {
    Part { id: PartId::new(), name: "P".into(), left_out_of_export: false, features: features.into_iter().collect() }
}

pub fn feature(kind: FeatureKind) -> Feature {
    Feature::new(kind)
}

/// A sketch and the box made from it, as `[sketch, extrude]`.
pub fn cube(offset: f64, size: [f64; 3]) -> [Feature; 2] {
    let sketch = sketch(PlaneRef::Xy { offset }, size[0], size[1]);
    let solid = extrude(sketch.id, size[2], Default::default());
    [sketch, solid]
}

pub fn fillet(solid: FeatureId, radius: f64) -> Feature {
    let name = format!("{solid}/cap/end|{solid}/side/1");
    feature(FeatureKind::Fillet { edges: vec![ShapeRef { kind: ShapeKind::Edge, name, neighbors: vec![] }], radius })
}

pub fn top(solid: FeatureId) -> ShapeRef {
    ShapeRef { kind: ShapeKind::Face, name: format!("{solid}/cap/end"), neighbors: vec![] }
}

pub fn ids(part: &Part) -> Vec<FeatureId> {
    part.features.iter().map(|feature| feature.id).collect()
}

pub fn set_distance(feature: &mut Feature, value: f64) {
    match &mut feature.kind {
        FeatureKind::Extrude { distance, .. } => *distance = value,
        other => panic!("{other:?} has no distance"),
    }
}

pub fn is_ok(built: &BuiltPart, feature: FeatureId) -> bool {
    matches!(built.statuses[&feature], FeatureStatus::Ok { .. })
}

/// The top of each body, in order.
pub fn heights(built: &BuiltPart) -> Vec<f64> {
    built.topology.bodies.iter().map(|body| body.bounds_max[2]).collect()
}
