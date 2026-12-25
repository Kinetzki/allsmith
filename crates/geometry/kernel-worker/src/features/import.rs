use allsmith_doc_model::{BodyId, FeatureId};
use allsmith_occt_bridge::{StepContent, read_step};

use crate::{
    error::{Result, import_failed, small_enough},
    state::{Body, PartState},
};

/// Every solid of the file becomes a body.
pub fn solids(state: &mut PartState, feature: FeatureId, file: Option<&[u8]>) -> Result<()> {
    let bytes = small_enough(file.ok_or_else(|| import_failed("the file is missing"))?)?;
    let StepContent { solids, left_out } = read_step(bytes).map_err(import_failed)?;
    let bodies = (0..).zip(solids).map(|(index, shape)| Body::from_file(BodyId { feature, index }, shape));
    state.bodies.extend(bodies);
    state.remark = match left_out {
        0 => None,
        1 => Some("1 shape of the file was left out because it is not a solid body or could not be read".into()),
        _ => Some(format!(
            "{left_out} shapes of the file were left out because they are not solid bodies or could not be read"
        )),
    };
    Ok(())
}
