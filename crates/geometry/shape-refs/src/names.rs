//! How faces and edges are named, shared by the worker that writes names and the resolver.
//!
//! A face name is `<feature>/<role>`. An edge is named after its two faces, `<face>|<face>`, so
//! it needs no history of its own.

use std::collections::BTreeMap;

use allsmith_doc_model::ShapeRef;

/// Blends between blends would double in length each time, so a longer list becomes its hash.
const MAX_LIST_CHARS: usize = 1000;

/// The name of the edge between two faces, whichever order they come in.
pub fn edge_name(a: &str, b: &str) -> String {
    join_sorted(&[a, b])
}

/// The name of a face that `feature` put where the faces `between` meet, such as a fillet.
pub fn blend_name(feature: &str, role: &str, between: &[&str]) -> String {
    let list = join_sorted(between);
    if list.len() > MAX_LIST_CHARS {
        return format!("{feature}/{role}/{:016x}", fnv1a(list.as_bytes()));
    }
    format!("{feature}/{role}/({list})")
}

/// Adds a shape's own name to its neighbours when other shapes in `shapes` share that name.
/// This tells the resolver later that the reference was to one of several.
pub fn mark_shared_names(shapes: &mut [&mut ShapeRef]) {
    let mut uses = BTreeMap::new();
    for shape in shapes.iter() {
        *uses.entry((shape.kind, shape.name.clone())).or_insert(0) += 1;
    }
    for shape in shapes {
        let is_shared = uses[&(shape.kind, shape.name.clone())] > 1;
        if is_shared && !is_one_of_several(shape) {
            shape.neighbors.push(shape.name.clone());
            shape.neighbors.sort_unstable();
        }
    }
}

/// An edge and how the faces at its two ends stand around it, as `turn` gives it.
pub struct TurnedEdge<'a> {
    pub edge: &'a mut ShapeRef,
    pub turn: String,
}

/// Tells apart edges that share their name and all neighbours, by adding the turn to those
/// neighbours. A shaft with one flat has two such edges: both lie between the flat and the
/// round side and run from one end of the shaft to the other. Going around an end, the flat
/// comes before the round side at one edge and after it at the other, whatever the dimensions.
///
/// Call this after `mark_shared_names`. Twins with equal turns stay ambiguous.
pub fn mark_twins(edges: &mut [TurnedEdge]) {
    let mut uses = BTreeMap::new();
    for TurnedEdge { edge, .. } in edges.iter() {
        *uses.entry((*edge).clone()).or_insert(0) += 1;
    }
    for TurnedEdge { edge, turn } in edges {
        if uses[&**edge] > 1 {
            edge.neighbors.push(turn.clone());
            edge.neighbors.sort_unstable();
        }
    }
}

/// `left` and `right` are the faces beside an edge when walking on the outside from its start
/// to its end. The others are those that touch only one of its ends. The result does not
/// depend on which end is called the start.
pub fn turn(left: &str, right: &str, at_start: &[&str], at_end: &[&str]) -> String {
    let towards = |end: &[&str], left: &str| format!("({}){left}", join_sorted(end));
    let ends = [towards(at_start, right), towards(at_end, left)];
    format!("turn/{:016x}", fnv1a(join_sorted(&[&ends[0], &ends[1]]).as_bytes()))
}

pub(crate) fn is_one_of_several(shape: &ShapeRef) -> bool {
    shape.neighbors.contains(&shape.name)
}

fn join_sorted(names: &[&str]) -> String {
    let mut names = names.to_vec();
    names.sort_unstable();
    names.join("|")
}

/// Written out because names are saved in projects, and std's hasher may change between releases.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use allsmith_doc_model::ShapeKind;

    use super::*;

    #[test]
    fn names_do_not_depend_on_the_order_of_faces() {
        assert_eq!(edge_name("b/side/1", "a/cap/end"), "a/cap/end|b/side/1");
        assert_eq!(edge_name("a/cap/end", "b/side/1"), "a/cap/end|b/side/1");
        assert_eq!(blend_name("f", "fillet", &["b/2", "b/3", "b/1"]), "f/fillet/(b/1|b/2|b/3)");
    }

    #[test]
    fn deeply_nested_blends_stay_short_and_distinct() {
        let mut name = String::from("b/side/1");
        for _ in 0..40 {
            name = blend_name("f", "fillet", &[&name, &name]);
            assert!(name.len() <= MAX_LIST_CHARS + 20, "{}", name.len());
        }
        let long = "x".repeat(MAX_LIST_CHARS);
        assert_ne!(blend_name("f", "fillet", &[&long, "a"]), blend_name("f", "fillet", &[&long, "b"]));
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn twin_edges_differ_in_their_turn() {
        // The two edges of a shaft with a flat, both walked from the bottom to the top.
        let one = turn("flat", "round", &["bottom"], &["top"]);
        let other = turn("round", "flat", &["bottom"], &["top"]);
        assert_ne!(one, other);
        assert_eq!(one, turn("round", "flat", &["top"], &["bottom"]), "walked the other way");

        let edge = |name: &str, neighbors: &[&str]| ShapeRef {
            kind: ShapeKind::Edge,
            name: name.into(),
            neighbors: neighbors.iter().map(|n| n.to_string()).collect(),
        };
        let mut edges = [edge("a|b", &["c"]), edge("a|b", &["c"]), edge("a|b", &["d"]), edge("a|c", &["c"])];
        let turns = [&one, &other, &one, &one];
        let mut turned: Vec<TurnedEdge> =
            edges.iter_mut().zip(turns).map(|(edge, turn)| TurnedEdge { edge, turn: turn.clone() }).collect();
        mark_twins(&mut turned);
        assert_eq!(edges[0].neighbors, ["c", &one]);
        assert_eq!(edges[1].neighbors, ["c", &other]);
        assert_eq!(
            (edges[2].neighbors.as_slice(), edges[3].neighbors.as_slice()),
            (&["d".into()][..], &["c".into()][..])
        );
    }

    #[test]
    fn only_shapes_that_share_a_name_are_marked() {
        let shape = |kind, name: &str, neighbors: &[&str]| ShapeRef {
            kind,
            name: name.into(),
            neighbors: neighbors.iter().map(|n| n.to_string()).collect(),
        };
        let mut shapes = [
            shape(ShapeKind::Face, "m/top", &["a/left", "z/slot"]),
            shape(ShapeKind::Face, "m/top", &["m/top", "z/slot"]),
            shape(ShapeKind::Face, "m/side", &["m/top"]),
            shape(ShapeKind::Edge, "m/side", &["m/top"]),
        ];
        mark_shared_names(&mut shapes.iter_mut().collect::<Vec<_>>());
        assert_eq!(shapes[0].neighbors, ["a/left", "m/top", "z/slot"]);
        assert_eq!(shapes[1].neighbors, ["m/top", "z/slot"]);
        assert_eq!(shapes[2].neighbors, ["m/top"]);
        assert_eq!(shapes[3].neighbors, ["m/top"]);
    }
}
