//! Flat scenes on a small screen.

use allsmith_flat_scene::FlatScene;
use allsmith_renderer::FlatViewport;

/// 400 x 400 pixels, on which the scenes of `scenes` have one pixel for each millimetre and the origin in the middle.
pub fn showing(scene: FlatScene) -> FlatViewport {
    let mut viewport = FlatViewport::default();
    viewport.resize(400.0, 400.0, 1.0);
    viewport.update(scene.into()).unwrap();
    viewport
}
