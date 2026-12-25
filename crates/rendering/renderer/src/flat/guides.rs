use std::sync::Arc;

use allsmith_flat_scene::Color;
use bytemuck::{Pod, Zeroable};

use crate::{RenderError, scene::MAX_ARRAY_BYTES};

/// Strokes of one colour that lie above everything else, such as connection lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub color: Color,
    /// In places of the scene and as in a piece: x and y of both ends, then the width.
    pub strokes: Vec<[f32; 5]>,
}

/// The strokes of all guides, as the graphics device reads them.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct GuideStroke {
    stroke: [f32; 5],
    color: Color,
}

/// Refuses guides that would spoil the picture.
pub(super) fn checked(guides: &[Guide]) -> Result<Arc<[GuideStroke]>, RenderError> {
    let strokes = || guides.iter().flat_map(|guide| &guide.strokes);
    if strokes().count() > MAX_ARRAY_BYTES / size_of::<GuideStroke>() {
        return Err(RenderError::BadScene("there are too many guides".to_owned()));
    }
    if strokes().flatten().any(|number| !number.is_finite()) {
        return Err(RenderError::BadScene("a guide has a number that is not finite".to_owned()));
    }
    let colored = guides
        .iter()
        .flat_map(|guide| guide.strokes.iter().map(move |stroke| GuideStroke { stroke: *stroke, color: guide.color }));
    Ok(colored.collect())
}
