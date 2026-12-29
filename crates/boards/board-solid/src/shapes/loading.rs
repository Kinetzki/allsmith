//! Gets one shape from its file to the kernel.

use std::sync::Arc;

use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, ShapeFile, StateId};
use allsmith_mesh_data::{Mesh, SceneShape};
use thiserror::Error;

use super::{ShapeFiles, ShapeKey, key::state_of};
use crate::{
    kernel::unexpected,
    solid::{BoxSize, Origin, Solid},
};

/// In millimetres. Nothing on a board is larger, so a shape that is has the wrong scale or is damaged.
const MAX_SIDE: f64 = 10_000.0;
/// In nanometres. A box needs some width in every direction.
const MIN_SIDE: i64 = 1_000;

/// Why a shape cannot be used.
#[derive(Debug, Error)]
pub(crate) enum LoadError {
    #[error("its file is missing")]
    Missing,
    #[error("its file has changed since it was loaded")]
    Changed,
    #[error("{0}")]
    File(String),
    #[error("it contains nothing solid, or is larger than 10 m")]
    NoSize,
    #[error("the 3D shape takes too long to read")]
    TooSlow,
    #[error("{0}")]
    Kernel(#[from] KernelError),
}

/// The content of a file at a scale, under the name for both.
pub(crate) struct Content {
    pub name: String,
    pub state: StateId,
}

/// The box around a shape, whose underside has its middle at `middle`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Extent {
    pub middle: [f64; 3],
    pub size: BoxSize,
}

impl Content {
    pub fn of(key: &ShapeKey, files: &dyn ShapeFiles) -> Result<Self, LoadError> {
        let content = files.content(&key.model()).map_err(LoadError::File)?.ok_or(LoadError::Missing)?;
        let name = key.name(&content);
        Ok(Self { state: state_of(&name), name })
    }

    /// Afterwards the kernel holds the shape.
    pub fn load(&self, key: &ShapeKey, files: &dyn ShapeFiles, kernel: &dyn Kernel) -> Result<SceneShape, LoadError> {
        if let Some(form) = files.prepared(&self.name) {
            match self.hand_over(ShapeFile::Prepared(form), kernel) {
                Ok((shape, _)) => return Ok(shape),
                Err(error @ KernelError::Unavailable { .. }) => return Err(error.into()),
                // It is damaged or comes from another version, so it has to be made again.
                Err(error) => tracing::info!(file = key.file, %error, "a prepared 3D shape cannot be used"),
            }
        }
        let file = files.step(&key.model()).map_err(LoadError::File)?;
        let answer = self.hand_over(ShapeFile::Step { file, scale: key.scale() }, kernel);
        let (shape, prepared) = answer.map_err(|error| match error {
            KernelError::Timeout => LoadError::TooSlow,
            error => error.into(),
        })?;
        if let Some(form) = prepared {
            files.keep_prepared(&self.name, &form);
        }
        Ok(shape)
    }

    fn hand_over(&self, shape: ShapeFile, kernel: &dyn Kernel) -> Result<(SceneShape, Option<Vec<u8>>), KernelError> {
        match kernel.call(KernelRequest::LoadShape { output: self.state, shape })? {
            KernelResponse::Shape { mesh, colors, prepared, .. } => {
                Ok((SceneShape::with_face_colors(mesh, &colors), prepared))
            }
            other => Err(unexpected(&other)),
        }
    }

    pub fn solid(&self, key: &ShapeKey, shape: SceneShape) -> Solid {
        Solid { state: self.state, shape: Arc::new(shape), origin: Origin::Loaded(key.clone()) }
    }
}

pub(crate) fn extent(mesh: &Mesh) -> Result<Extent, LoadError> {
    let range = |axis: usize| {
        let along = mesh.positions.iter().skip(axis).step_by(3).map(|value| f64::from(*value));
        along.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| (low.min(value), high.max(value)))
    };
    let ranges = [0, 1, 2].map(range);
    let sides = ranges.map(|(low, high)| high - low);
    if !sides.iter().all(|side| (0.0..=MAX_SIDE).contains(side)) {
        return Err(LoadError::NoSize);
    }
    let [(left, right), (front, back), (underside, _)] = ranges;
    Ok(Extent {
        middle: [left.midpoint(right), front.midpoint(back), underside],
        size: sides.map(|side| ((side * 1e6).round() as i64).max(MIN_SIDE)),
    })
}
