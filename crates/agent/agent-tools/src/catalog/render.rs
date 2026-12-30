//! Pictures of the project as it is now.

mod inside;
mod sheet;
mod view;

use crate::tool::Tool;

const USUAL_SIZE: (u32, u32) = (1024, 768);

pub fn tools() -> Vec<Tool> {
    vec![view::tool(), sheet::tool()]
}

fn size(width: Option<u32>, height: Option<u32>) -> (u32, u32) {
    (width.unwrap_or(USUAL_SIZE.0), height.unwrap_or(USUAL_SIZE.1))
}
