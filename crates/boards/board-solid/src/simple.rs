//! What stands in for a component without a 3D shape (D134).

use std::sync::Arc;

use allsmith_mesh_data::{Mesh, SceneShape};
use allsmith_sketch_outline::Segment;
use allsmith_stand_in::{Block, SimpleBody};

use crate::{
    prism::{Cap, add_sides, as_one_face},
    solid::Solid,
};

/// A simple body in two forms, which are the same solid for the kernel.
#[derive(Debug, Clone)]
pub(crate) struct Simple {
    /// With pins, feet and the dot at the first pin, which are only seen (A571).
    pub dressed: Arc<Solid>,
    /// For sheets (A140).
    pub block: Arc<Solid>,
}

impl Simple {
    pub fn new(body: &SimpleBody) -> Self {
        let block = Solid::block(&body.block);
        let dressed = Solid { shape: Arc::new(look(body)), origin: block.origin.clone(), ..block };
        Self { dressed: Arc::new(dressed), block: Arc::new(block) }
    }
}

fn look(SimpleBody { block, legs, dot, .. }: &SimpleBody) -> SceneShape {
    let mut mesh = Mesh::default();
    let edge = &*block.outline;
    // The top leaves room for the dot, because two faces in one place would flicker.
    let room = dot.map(|dot| [Segment { clockwise: true, ..dot.circle }]);
    let around_dot: Vec<&[Segment]> = [edge].into_iter().chain(room.as_ref().map(|room| &room[..])).collect();
    Cap::new(&[edge]).add_underside(&mut mesh, block.from);
    Cap::new(&around_dot).add_top(&mut mesh, block.to);
    add_sides(&mut mesh, edge, [block.from, block.to]);
    let mut colors = vec![block.color; mesh.faces.len()];
    if let Some(dot) = dot {
        Cap::new(&[[dot.circle]]).add_top(&mut mesh, block.to);
        colors.push(dot.color);
    }
    for Block { outline, from, to, color } in legs {
        as_one_face(&mut mesh, |mesh| {
            let cap = Cap::new(&[outline]);
            cap.add_underside(mesh, *from);
            cap.add_top(mesh, *to);
            add_sides(mesh, outline, [*from, *to]);
        });
        colors.push(*color);
    }
    SceneShape::with_face_colors(mesh, &colors)
}
