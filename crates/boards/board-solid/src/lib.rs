//! Gives boards their bodies in space: a plate with holes, and the components on it.
//!
//! What they look like is worked out here, so that it can follow every change. The kernel makes the same solids when
//! they are compared, exported or drawn on a sheet, and it is what loads 3D shapes.

mod board;
mod component;
mod holes;
mod ids;
mod kernel;
mod place;
mod plate;
mod prism;
mod shapes;
mod simple;
mod solid;

pub use board::{BoardSolid, Source};
pub use component::{ComponentSolid, Reason, StandIn, has_simple_body};
pub use place::height_of;
pub use plate::{BoardSolidError, Plate};
pub use shapes::{Loading, ShapeFiles, Shapes};
pub use solid::{Body, Solid};

pub use allsmith_stand_in::{Height, HeightOrigin};
