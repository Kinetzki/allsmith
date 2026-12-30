//! Finds what touches, and what is still to be connected.

use allsmith_electronics_model::{CopperLayer, Layer, NetName, Patch};
use allsmith_electronics_state::{BoardItem, OpenConnection};

use crate::{
    Copper, CopperShape, distance,
    lines::{End, Joined, shortest_lines},
    union::Union,
};

/// Copper of one net that touches, whole or through others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Group {
    /// Positions in `Copper::shapes`.
    pub shapes: Vec<usize>,
    pub pieces: Vec<Piece>,
}

/// A piece of a filled area, by its position there and that of the area in the list the copper was made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Piece {
    pub area: usize,
    pub piece: usize,
}

impl Copper {
    /// All copper of a net, with that together that touches.
    pub fn groups(&self, net: &NetName) -> Vec<Group> {
        self.groups_apart(net, &|_| false)
    }

    /// The same if what is apart touched only what is apart, too.
    pub fn groups_apart(&self, net: &NetName, is_apart: &dyn Fn(BoardItem) -> bool) -> Vec<Group> {
        let shapes = self.shapes_of(net);
        let areas: Vec<_> =
            self.areas().enumerate().filter(|(_, area)| area.filled.net.as_ref() == Some(net)).collect();
        // The union counts the shapes first and then the pieces, area by area.
        let mut pieces = Vec::new();
        let mut starts = Vec::with_capacity(areas.len());
        for (area, copper) in &areas {
            starts.push(shapes.len() + pieces.len());
            pieces.extend((0..copper.filled.pieces.len()).map(|piece| Piece { area: *area, piece }));
        }
        let mut union = Union::new(shapes.len() + pieces.len());
        self.join_shapes(shapes, is_apart, &mut union);
        for (place, (_, area)) in areas.iter().enumerate() {
            let layer = Layer::Copper(area.filled.layer);
            for (position, &index) in shapes.iter().enumerate() {
                let shape = &self.shapes()[index];
                if shape.layers.contains(layer) && area.reaches(shape.bounds) && !is_apart(shape.item) {
                    let touched = shape.patches.iter().flat_map(|patch| area.touched_by(&patch.core, patch.radius));
                    touched.for_each(|piece| union.join(position, starts[place] + piece));
                }
            }
            for (other_place, (_, other)) in areas.iter().enumerate().skip(place + 1) {
                if other.filled.layer == area.filled.layer {
                    let pairs = area.touches(other).into_iter();
                    pairs.for_each(|(piece, found)| union.join(starts[place] + piece, starts[other_place] + found));
                }
            }
        }
        let groups = union.groups().into_iter().map(|members| {
            let first_piece = members.partition_point(|member| *member < shapes.len());
            let (of_shapes, of_pieces) = members.split_at(first_piece);
            Group {
                shapes: of_shapes.iter().map(|member| shapes[*member]).collect(),
                pieces: of_pieces.iter().map(|member| pieces[member - shapes.len()]).collect(),
            }
        });
        groups.collect()
    }

    /// The pieces of filled areas of a net that this touches on a layer.
    pub fn pieces_touched(&self, net: &NetName, layer: CopperLayer, patch: &Patch) -> Vec<Piece> {
        let Some(bounds) = patch.bounds() else { return Vec::new() };
        let of_net = self.areas().enumerate().filter(|(_, area)| {
            area.filled.layer == layer && area.filled.net.as_ref() == Some(net) && area.reaches(bounds)
        });
        let touched = of_net.flat_map(|(area, copper)| {
            copper.touched_by(&patch.core, patch.radius).into_iter().map(move |piece| Piece { area, piece })
        });
        touched.collect()
    }

    /// Joins the groups of every net with as few and short lines as possible.
    pub fn open_connections(&self) -> Vec<OpenConnection> {
        self.open_connections_apart(|_| false)
    }

    /// The same if these items were lifted off the board, so that nothing that stays there leads to them any more.
    /// Where a line could begin at one of them or at what stays, as at the end of a track in a pad, it begins at what
    /// stays.
    pub fn open_connections_apart(&self, is_apart: impl Fn(BoardItem) -> bool) -> Vec<OpenConnection> {
        let mut open = Vec::new();
        for net in self.nets() {
            // A piece of an area that was kept although nothing connects it asks for no connection either.
            let mut groups = self.groups_apart(net, &is_apart);
            groups.retain(|group| !group.shapes.is_empty());
            if groups.len() < 2 {
                continue;
            }
            let joined = |group: &Group| {
                let is_apart = group.shapes.iter().any(|shape| is_apart(self.shapes()[*shape].item));
                Joined { ends: self.ends(group), is_apart }
            };
            let groups: Vec<_> = groups.iter().map(joined).collect();
            open.extend(shortest_lines(&groups).into_iter().map(|[from, to]| OpenConnection {
                net: net.clone(),
                from: from.at,
                to: to.at,
                items: [from.item, to.item],
            }));
        }
        open
    }

    fn join_shapes(&self, members: &[usize], is_apart: &dyn Fn(BoardItem) -> bool, union: &mut Union) {
        for (position, &index) in members.iter().enumerate() {
            let shape = &self.shapes()[index];
            for found in self.within(shape.bounds) {
                let other = &self.shapes()[found];
                // Every pair comes up twice, once from each side.
                if let Ok(earlier) = members[..position].binary_search(&found)
                    && !union.is_joined(position, earlier)
                    && is_apart(shape.item) == is_apart(other.item)
                    && self.touch(shape, other)
                {
                    union.join(position, earlier);
                }
            }
        }
    }

    fn touch(&self, a: &CopperShape, b: &CopperShape) -> bool {
        a.layers.iter().any(|layer| b.layers.contains(layer))
            && a.patches.iter().any(|patch| b.patches.iter().any(|other| distance(patch, other) == 0.0))
    }

    /// Where a line to this group can end, every place once.
    fn ends(&self, group: &Group) -> Vec<End> {
        let of_shapes = group.shapes.iter().flat_map(|&index| {
            let (shape, middle) = (&self.shapes()[index], self.middle_of(index));
            let corners = shape.patches.iter().flat_map(|patch| patch.core.iter().copied());
            let places = middle.into_iter().chain(corners.filter(move |_| middle.is_none()));
            places.map(move |at| End { at, item: shape.item })
        });
        let areas: Vec<_> = self.areas().collect();
        let of_pieces = group.pieces.iter().flat_map(|piece| {
            let area = areas[piece.area];
            area.places(piece.piece).map(move |at| End { at, item: BoardItem::Area(area.filled.area) })
        });
        let mut ends: Vec<_> = of_shapes.chain(of_pieces).collect();
        ends.sort_unstable();
        ends.dedup_by_key(|end| end.at);
        ends
    }
}
