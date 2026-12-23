use allsmith_doc_model::{BodyId, FeatureId};
use allsmith_kernel_proto::KernelError;
use allsmith_occt_bridge::{StepContent, read_step};

use crate::{
    error::Result,
    named::NamedShape,
    state::{Body, PartState},
};

const MAX_STEP_BYTES: usize = 200 * 1024 * 1024;

/// Every solid of the file becomes a body. The file never changes, so its faces are numbered.
pub fn solids(state: &mut PartState, feature: FeatureId, file: Option<&[u8]>) -> Result<()> {
    let failed = |reason: String| KernelError::ImportFailed { reason };
    let bytes = file.ok_or_else(|| failed("the file is missing".into()))?;
    if bytes.len() > MAX_STEP_BYTES {
        return Err(failed("the file is larger than 200 MB".into()));
    }
    let StepContent { solids, left_out } = read_step(bytes).map_err(|error| failed(error.to_string()))?;
    for (index, shape) in (0..).zip(solids) {
        let names = (0..shape.face_count()).map(|face| format!("{feature}/face/{index}/{face}")).collect();
        state.bodies.push(Body { id: BodyId { feature, index }, solid: NamedShape { shape, names } });
    }
    state.remark = match left_out {
        0 => None,
        1 => Some("1 shape of the file was left out because it is not a solid body or could not be read".into()),
        _ => Some(format!(
            "{left_out} shapes of the file were left out because they are not solid bodies or could not be read"
        )),
    };
    Ok(())
}
