//! Works out where the parts of an assembly go when it is pulled apart.

mod circles;
mod direction;
mod groups;
mod heights;
mod levels;
mod lines;
mod order;
mod relation;
mod scale;
mod seen;
mod sideways;
mod space;
mod stack;
mod tree;
mod walls;

use std::collections::BTreeSet;

use allsmith_doc_model::{Member, Point3, Transform};
use allsmith_mesh_data::Mesh;
use glam::DVec3;

use crate::{
    direction::{by_height, main_direction, upwards},
    groups::LastCheck,
    scale::Scale,
    seen::{LastViews, Seen},
    sideways::Exits,
    space::{Bounds, Frame},
    stack::Stack,
    tree::{Joint, Tree},
};

/// A part or a board, which moves as one.
pub struct Item<'a> {
    /// Equal ones that are at the same height leave as one (A465).
    pub member: Member,
    pub bodies: Vec<PlacedMesh<'a>>,
    pub is_grounded: bool,
}

/// A mesh where it stands in the assembly.
pub struct PlacedMesh<'a> {
    pub mesh: &'a Mesh,
    pub place: Transform,
}

/// A joint between two items, by their positions in the list.
#[derive(PartialEq)]
pub struct Link {
    pub parent: usize,
    pub child: usize,
    /// The direction along which the two sides meet, in the assembly. `None` when nobody knows it.
    pub axis: Option<Point3>,
}

pub struct Ways {
    /// Where each item goes until the assembly is fully apart, in millimetres. One that cannot be seen has no way.
    pub of_items: Vec<Point3>,
    /// How often one of two parts had to go to the other side, because parts lie on each other in a circle (A483).
    pub turned: usize,
}

/// An item that can be seen, looked at along the direction in which most parts leave.
struct Part<'a> {
    /// Its position in the list of items.
    at: usize,
    item: &'a Item<'a>,
    seen: Seen,
}

/// All that can be seen, and how it is joined.
struct Assembly<'a> {
    parts: Vec<Part<'a>>,
    /// The space in which most parts leave upwards.
    main: Frame,
    tree: Tree,
    /// Pairs of parts with a joint, the lower position first.
    joined: BTreeSet<(usize, usize)>,
    /// The part that keeps its place (A461).
    stays: usize,
    scale: Scale,
}

pub fn ways(items: &[Item<'_>], links: &[Link]) -> Ways {
    let mut ways = Ways { of_items: vec![[0.0; 3]; items.len()], turned: 0 };
    let Some(assembly) = Assembly::new(items, links) else { return ways };
    let mut views = LastViews::new(&assembly.parts);
    let exits = Exits::new(&assembly, &mut views);
    let mut stacks = vec![Stack::main(&assembly, &exits)];
    for axis in (0..exits.axes.len()).filter(|axis| exits.of_parts.iter().flatten().any(|exit| exit.axis == *axis)) {
        stacks.push(Stack::sideways(&assembly, &exits, &stacks[0], axis, views.along(exits.axes[axis])));
    }
    ways.turned = stacks.iter().map(|stack| stack.turned).sum();
    let places = LastCheck::new(&assembly, &exits, &stacks).ways(&stacks, &mut views);
    for (part, way) in assembly.parts.iter().zip(places) {
        ways.of_items[part.at] = way.to_array();
    }
    ways
}

impl<'a> Assembly<'a> {
    /// `None` when nothing can be seen.
    fn new(items: &'a [Item<'a>], links: &[Link]) -> Option<Self> {
        let mut main = Frame::along(DVec3::Z);
        let mut parts = seen_along(items, &main);
        let direction = main_direction(&parts, &joints(&parts, links));
        if direction != main.direction() {
            main = Frame::along(direction);
            parts = seen_along(items, &main);
        }
        let room = parts.iter().map(|part| part.seen.bounds).reduce(Bounds::and)?;
        let stays = largest(&parts, 0..parts.len())?;
        let joints = joints(&parts, links);
        let tree = Tree::new(parts.len(), stays, &joints);
        let joined = joints.iter().map(|joint| in_order(joint.parent, joint.child)).collect();
        Some(Self { parts, main, tree, joined, stays, scale: Scale(room.size().max_element()) })
    }

    fn are_joined(&self, a: usize, b: usize) -> bool {
        self.joined.contains(&in_order(a, b))
    }

    /// The one that stays among parts that come apart from each other.
    fn base(&self, parts: &[usize]) -> Option<usize> {
        if parts.contains(&self.stays) { Some(self.stays) } else { largest(&self.parts, parts.iter().copied()) }
    }
}

fn in_order(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// The parts in an order of their own, so that the one of the list decides nothing.
fn seen_along<'a>(items: &'a [Item<'a>], frame: &Frame) -> Vec<Part<'a>> {
    let part = |(at, item)| Some(Part { at, item, seen: Seen::new(item, frame)? });
    let mut parts: Vec<Part<'a>> = items.iter().enumerate().filter_map(part).collect();
    parts.sort_by(|a, b| {
        let (a, b) = (a.seen.bounds, b.seen.bounds);
        by_height(&a.low, &b.low).then_with(|| by_height(&a.high, &b.high))
    });
    parts
}

/// The largest one that is grounded, or the largest of all (A461). Of equal ones it is the first.
fn largest(parts: &[Part<'_>], among: impl Iterator<Item = usize>) -> Option<usize> {
    // The last digits of equal parts differ.
    const LARGER: f64 = 1.001;
    let rank = |part: usize| (parts[part].item.is_grounded, parts[part].seen.bounds.volume());
    among.reduce(|best, next| {
        let ((is_grounded, volume), (is_next_grounded, volume_of_next)) = (rank(best), rank(next));
        let is_larger = is_next_grounded == is_grounded && volume_of_next > volume * LARGER;
        if is_larger || is_next_grounded && !is_grounded { next } else { best }
    })
}

/// Leaves out joints of what cannot be seen, and those of a part with itself.
fn joints(parts: &[Part<'_>], links: &[Link]) -> Vec<Joint> {
    let find = |item: usize| parts.iter().position(|part| part.at == item);
    let joint = |link: &Link| {
        Some(Joint { parent: find(link.parent)?, child: find(link.child)?, axis: link.axis.and_then(upwards) })
    };
    links.iter().filter_map(joint).filter(|joint| joint.parent != joint.child).collect()
}
