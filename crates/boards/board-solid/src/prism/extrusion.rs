use allsmith_doc_model::{
    BodyOperation, EntityId, ExtrudeDirection, Feature, FeatureId, FeatureKind, PlaneRef, Point2, Sketch, SketchEntity,
    SketchGeometry,
};
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, StateId};
use allsmith_sketch_outline::{Curve, SegmentKind};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::Prism;
use crate::ids::id_from;

/// How the kernel makes a prism: from a sketch, and from that sketch extruded.
#[derive(Debug, Clone)]
pub(crate) struct Extrusion {
    /// Each with the state after it.
    steps: [(Feature, StateId); 2],
}

impl Extrusion {
    pub fn new(prism: Prism<'_>, feature: FeatureId) -> Self {
        let sketch = FeatureId(id_from(&format!("sketch of {feature}")));
        let drawn = FeatureKind::Sketch { sketch: drawn(prism) };
        let extruded = FeatureKind::Extrude {
            sketch,
            distance: prism.height,
            direction: ExtrudeDirection::Normal,
            until: None,
            other_side: None,
            operation: BodyOperation::NewBody,
        };
        let step = |id: FeatureId, kind: FeatureKind| Feature { id, ..Feature::new(kind) };
        let (first, second) = (step(sketch, drawn), step(feature, extruded));
        let before = state_after(&[0; 32], &first);
        let state = state_after(&before.0, &second);
        Self { steps: [(first, before), (second, state)] }
    }

    pub fn state(&self) -> StateId {
        self.steps[1].1
    }

    pub fn build(&self, kernel: &dyn Kernel) -> Result<(), KernelError> {
        let mut input = None;
        for (feature, output) in &self.steps {
            let feature = Box::new(feature.clone());
            let answer = kernel.call(KernelRequest::Build { input, output: *output, feature, import: None })?;
            if !matches!(answer, KernelResponse::Built { .. }) {
                return Err(crate::kernel::unexpected(&answer));
            }
            input = Some(*output);
        }
        Ok(())
    }
}

/// Each curve has points of its own, numbered through. Only the ids of curves appear in names.
fn drawn(prism: Prism<'_>) -> Sketch {
    let mut entities = Vec::new();
    for Curve { entity, segment } in prism.area.loops().flat_map(|line| &line.curves) {
        let mut point = |at: Point2| {
            let id = EntityId(Uuid::from_u128(entities.len() as u128 + 1));
            entities.push(SketchEntity { id, ..SketchEntity::new(SketchGeometry::Point { at }) });
            id
        };
        let geometry = match segment.kind {
            SegmentKind::Line => SketchGeometry::Line { start: point(segment.start), end: point(segment.end) },
            SegmentKind::Circle => SketchGeometry::Circle { center: point(segment.center), radius: segment.radius },
            SegmentKind::Arc => {
                let [center, start, end] = [segment.center, segment.start, segment.end].map(&mut point);
                // An arc of a sketch always runs counter-clockwise.
                let (start, end) = if segment.clockwise { (end, start) } else { (start, end) };
                SketchGeometry::Arc { center, start, end }
            }
        };
        entities.push(SketchEntity { id: *entity, ..SketchEntity::new(geometry) });
    }
    Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities, constraints: Vec::new() }
}

fn state_after(before: &[u8; 32], feature: &Feature) -> StateId {
    let content = serde_json::to_vec(feature).expect("features have string keys only");
    StateId(Sha256::new_with_prefix(before).chain_update(content).finalize().into())
}
