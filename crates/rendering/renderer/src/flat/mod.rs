//! Flat scenes: what is shown of them, what lies above them, and what is under a point.

mod camera;
mod check;
mod drawing;
mod grid;
mod guides;
mod highlight;
mod index;
mod lit;
mod names;
mod parts;
mod pick;
mod pose;
mod preview;
mod viewport;

pub(crate) use camera::FlatCamera;
use drawing::ShownPiece;
pub(crate) use grid::Grid;
pub use guides::Guide;
pub(crate) use guides::GuideStroke;
pub(crate) use highlight::{Highlight, Shapes};
use names::Names;
pub use pose::Pose;
pub use viewport::FlatViewport;
