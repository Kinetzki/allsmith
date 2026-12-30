//! Posts under the mounting holes, and what is screwed into them (A774).

use allsmith_doc_model::Point2;
use allsmith_fasteners::{Insert, SIZES, ScrewSize, StandardKind};
use allsmith_sketch_outline::points::distance;
use serde::Serialize;
use ts_rs::TS;

use super::{BoardComponent, BoardShape, Bulk, CaseSizes, FREE, MountingHole, edge::Edge, rounded_up};

const FOR_BOARDS: [&str; 4] = ["M2", "M2.5", "M3", "M4"];
/// How much a hole may differ from the finest one for its screw.
const CLOSE: f64 = 0.15;
/// What stays of the floor under the hole for an insert.
const GROUND: f64 = 1.0;
/// Below an insert, for the plastic that it pushes ahead.
const BEHIND_INSERT: f64 = 1.0;
/// Between the tip of a screw and the end of its hole.
const BEHIND_SCREW: f64 = 0.3;

/// A standard part that a case needs.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct NeededPart {
    pub kind: StandardKind,
    /// Such as `M3`.
    pub size: &'static str,
    /// Null for kinds that have one length for each size.
    pub length: Option<f64>,
    pub count: u32,
}

/// The board lies on it, and a tube of the lid presses on the board from above. One screw holds all of them together.
#[derive(Debug, Clone, Copy)]
pub struct Post {
    pub at: Point2,
    pub size: &'static ScrewSize,
    pub insert: Insert,
}

impl Post {
    pub fn diameter(&self) -> f64 {
        rounded_up(self.insert.hole + 2.0 * self.insert.wall)
    }

    /// Twice as wide as the hole, about as much as boards keep free for the head of a screw.
    pub fn tube(&self) -> f64 {
        2.0 * self.size.holes.fine
    }

    /// Of the hole for the insert, as a formula.
    pub fn depth(&self) -> String {
        format!("min({}, $below + $floor - {GROUND})", rounded_up(self.insert.length + BEHIND_INSERT))
    }

    fn depth_in(&self, sizes: &CaseSizes) -> f64 {
        (self.insert.length + BEHIND_INSERT).min(sizes.below + sizes.floor - GROUND)
    }

    /// How much room below the board the insert needs.
    pub fn least_below(&self, floor: f64) -> f64 {
        rounded_up(self.insert.length + GROUND - floor)
    }

    /// The shortest and the longest screw that will do. It has to go in as far as it is thick.
    fn lengths(&self, board: f64, sizes: &CaseSizes) -> [f64; 2] {
        let through = sizes.floor + sizes.above + board;
        [through + self.size.diameter, through + self.depth_in(sizes) - BEHIND_SCREW]
    }

    /// The longest usual one that will do.
    pub fn screw(&self, board: f64, sizes: &CaseSizes) -> Option<f64> {
        let [shortest, longest] = self.lengths(board, sizes);
        let mut lengths = StandardKind::CapScrew.usual_lengths(self.size).into_iter();
        lengths.rfind(|length| (shortest - 1e-6..=longest + 1e-6).contains(length))
    }
}

/// Those for each size of screw.
pub fn by_size(posts: &[Post]) -> impl Iterator<Item = (&'static str, Vec<Post>)> {
    let of = |name| posts.iter().filter(|post| post.size.name == name).copied().collect::<Vec<_>>();
    FOR_BOARDS.into_iter().map(move |name| (name, of(name))).filter(|(_, posts)| !posts.is_empty())
}

/// One for each hole that can have one, and for the others why not.
pub fn posts(board: &BoardShape, edge: &Edge, gap: f64) -> (Vec<Post>, Vec<String>) {
    let (mut posts, mut without) = (Vec::new(), Vec::new());
    for hole in &board.holes {
        match post(board, hole, edge, gap, &posts) {
            Ok(post) => posts.push(post),
            Err(reason) => without.push(format!("{} gets no screw, because {reason}.", hole.name)),
        }
    }
    (posts, without)
}

fn post(board: &BoardShape, hole: &MountingHole, edge: &Edge, gap: f64, others: &[Post]) -> Result<Post, String> {
    let MountingHole { at, diameter, .. } = *hole;
    let is_for =
        |size: &&ScrewSize| FOR_BOARDS.contains(&size.name) && (size.holes.fine - diameter).abs() <= CLOSE + 1e-9;
    let Some((size, insert)) = SIZES.iter().find(is_for).and_then(|size| Some((size, size.insert?))) else {
        return Err(format!("none from M2 to M4 fits its {} mm", rounded_up(diameter)));
    };
    let post = Post { at, size, insert };
    if edge.outside(at) + post.tube() / 2.0 + FREE > gap {
        return Err("it is too close to the edge of the board".to_owned());
    }
    let is_beside = |other: &Post| distance(at, other.at) < (post.diameter() + other.diameter()) / 2.0 + FREE;
    if others.iter().any(is_beside) {
        return Err("it is too close to another one".to_owned());
    }
    let in_the_way = |diameter: f64, bulk: fn(&BoardComponent) -> Option<Bulk>| {
        let is_close = |component: &&BoardComponent| {
            bulk(component).is_some_and(|bulk| component.distance(&bulk, at) < diameter / 2.0 + FREE)
        };
        board.components.iter().find(is_close).map(|component| &component.name)
    };
    if let Some(name) = in_the_way(post.diameter(), |component| component.below) {
        return Err(format!("{name} is where its post would stand"));
    }
    if let Some(name) = in_the_way(post.tube(), |component| component.above) {
        return Err(format!("{name} is where the lid would press on the board"));
    }
    Ok(post)
}

/// One screw and one insert for each post. Tells for which of them there is no usual screw.
pub fn needed(posts: &[Post], board: f64, sizes: &CaseSizes) -> (Vec<NeededPart>, Vec<String>) {
    let (mut parts, mut without) = (Vec::new(), Vec::new());
    for (size, posts) in by_size(posts) {
        let count = posts.len() as u32;
        match posts[0].screw(board, sizes) {
            length @ Some(_) => parts.push(NeededPart { kind: StandardKind::CapScrew, size, length, count }),
            None => {
                let [shortest, longest] = posts[0].lengths(board, sizes).map(rounded_up);
                without.push(format!(
                    "No {size} screw of a usual length fits. It would have to be from {shortest} to {longest} mm long."
                ));
            }
        }
        parts.push(NeededPart { kind: StandardKind::Insert, size, length: None, count });
    }
    (parts, without)
}
