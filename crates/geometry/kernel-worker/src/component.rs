//! The 3D shapes of electronic components.

use allsmith_doc_model::{BodyId, FeatureId};
use allsmith_kernel_proto::{KernelResponse, ShapeFile, StateId};
use allsmith_occt_bridge::{ColoredContent, Meshed, OcctError, read_colored_step, stored_mesh};
use uuid::Uuid;

use crate::{
    error::{Result, import_failed, rejected, small_enough},
    look::{Look, meshed},
    mesh,
    prepared::{self, Component},
    state::{Body, PartState},
};

/// From a millimetre for a kilometre to the reverse. Any other factor is a mistake.
const SCALES: std::ops::RangeInclusive<f64> = 1e-6..=1e6;

/// The shape as a part to keep as `output`, and the answer.
pub fn load(output: StateId, file: &ShapeFile) -> Result<(PartState, KernelResponse)> {
    let (component, prepared) = match file {
        ShapeFile::Step { file, scale } => {
            let component = read_step(small_enough(file)?, *scale)?;
            let form = prepared::write(&component).map_err(import_failed)?;
            // One that is too large to be accepted would be of no use.
            (component, small_enough(&form).is_ok().then_some(form))
        }
        ShapeFile::Prepared(form) => (prepared::read(small_enough(form)?).map_err(import_failed)?, None),
    };
    let Component { solids, colors, left_out } = component;
    let mesh = mesh::from_data(stored_mesh(&solids).map_err(import_failed)?);
    if mesh.faces.len() != colors.len() {
        return Err(import_failed("the shape has another number of faces than of colours"));
    }
    let state = part(output, solids).map_err(import_failed)?;
    Ok((state, KernelResponse::Shape { mesh, colors, prepared, left_out }))
}

fn read_step(file: &[u8], scale: [f64; 3]) -> Result<Component> {
    if let Some(factor) = scale.iter().find(|factor| !SCALES.contains(&factor.abs())) {
        return Err(rejected(format!("a component cannot be scaled by {factor}")));
    }
    let ColoredContent { solids, colors, left_out } = read_colored_step(file, scale).map_err(import_failed)?;
    let solids = solids.iter().map(meshed).collect::<std::result::Result<_, _>>().map_err(import_failed)?;
    Ok(Component { solids, colors, left_out })
}

/// No feature made the solids, so the state's id stands for one in the names of their faces.
fn part(id: StateId, solids: Vec<Meshed>) -> std::result::Result<PartState, OcctError> {
    let feature = FeatureId(Uuid::from_bytes(std::array::from_fn(|byte| id.0[byte])));
    let body = |(index, solid): (u32, &Meshed)| Ok(Body::from_file(BodyId { feature, index }, solid.plain()?));
    let bodies = (0..).zip(&solids).map(body).collect::<std::result::Result<_, OcctError>>()?;
    Ok(PartState::from_file(bodies, Look::new(solids)?))
}
