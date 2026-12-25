//! Tells whether tracks and vias may lie where somebody wants them (D43).

use std::{cmp::Ordering, collections::HashSet, slice, sync::Arc};

use allsmith_copper_geometry::{CopperShape, Hole};
use allsmith_electronics_model::{Bounds, CopperLayer, Layer, LayerSet, NetName, Patch, Track, Via};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule};
use rstar::{
    AABB, RTree,
    primitives::{GeomWithData, Rectangle},
};

use crate::{
    clash::Clash,
    edge,
    findings::Finding,
    ground::Ground,
    holes::{self, HolePair},
    keepouts::{self, Keepout},
    off_limits::OffLimits,
    pairs,
    sizes::{TooSmall, of_track, of_via},
};

struct Piece<'a> {
    shape: CopperShape,
    hole: Option<Hole>,
    too_small: Option<TooSmall<'a>>,
}

/// Everything that a new piece can get in the way of.
struct Surroundings<'a, 'g> {
    ground: &'a Ground<'g>,
    keepouts: Vec<Keepout>,
    outside: Option<OffLimits>,
    pieces: &'a [Piece<'a>],
    /// The pieces by their position in the list.
    places: RTree<GeomWithData<Rectangle<[i64; 2]>, usize>>,
    /// What the board already has under these names is about to be replaced.
    replaced: HashSet<BoardItem>,
    /// Nothing has to stay further apart.
    reach: i64,
}

pub fn check(ground: &Ground, tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> Vec<BoardProblem> {
    let tracks = tracks.iter().filter_map(|track| Piece::of_track(ground, track));
    let pieces: Vec<_> = tracks.chain(vias.iter().filter_map(|via| Piece::of_via(ground, via))).collect();
    let Some(bounds) = pieces.iter().map(|piece| piece.shape.bounds).reduce(Bounds::and) else { return Vec::new() };
    let places = pieces.iter().enumerate().map(|(index, piece)| {
        let Bounds { min, max } = piece.shape.bounds;
        GeomWithData::new(Rectangle::from_corners([min.x, min.y], [max.x, max.y]), index)
    });
    let surroundings = Surroundings {
        ground,
        keepouts: keepouts::all(ground, Some(bounds)),
        outside: edge::outside(ground),
        pieces: &pieces,
        places: RTree::bulk_load(places.collect()),
        replaced: pieces.iter().map(|piece| piece.shape.item).collect(),
        reach: pieces.iter().map(|piece| piece.shape.clearance.usual).fold(ground.copper.reach(), i64::max),
    };
    let problems = pieces.iter().filter_map(|piece| {
        let (rule, mut finding) = surroundings.first_problem(piece)?;
        finding.items.sort_by_key(|item| *item != piece.shape.item);
        Some(finding.into_problem(rule))
    });
    problems.collect()
}

impl<'a> Piece<'a> {
    fn of_track(ground: &Ground, track: &'a Track) -> Option<Self> {
        let patch = Patch::line(track.from, track.to, track.width.nm());
        let layers = LayerSet::from_iter([Layer::Copper(track.layer)]);
        let shape = shape(ground, BoardItem::Track(track.id), track.net.as_ref(), layers, patch)?;
        Some(Self { shape, hole: None, too_small: of_track(ground.minimum(), track) })
    }

    fn of_via(ground: &Ground, via: &'a Via) -> Option<Self> {
        let stack = CopperLayer::stack(ground.state.board.copper_layers);
        let layers: LayerSet = stack.filter(|layer| via.reaches(*layer)).map(Layer::Copper).collect();
        let patch = Patch::disc(via.at, via.diameter.nm() / 2);
        let item = BoardItem::Via(via.id);
        // One that is not on the board yet has all rings until something shows that it does not need them.
        let ringed = layers.without(ground.copper.bare_layers(item));
        let shape = shape(ground, item, via.net.as_ref(), ringed, patch)?;
        let hole = Hole {
            item,
            net: via.net.clone(),
            patch: Patch::disc(via.at, via.hole.nm() / 2),
            is_plated: true,
            layers,
            clearance: shape.clearance,
        };
        Some(Self { shape, hole: Some(hole), too_small: of_via(ground.minimum(), via).next() })
    }
}

fn shape(
    ground: &Ground,
    item: BoardItem,
    net: Option<&NetName>,
    layers: LayerSet,
    patch: Patch,
) -> Option<CopperShape> {
    let (bounds, clearance) = (patch.bounds()?, ground.copper.clearance_of(net));
    let (net, patches, text_box, tied) = (net.cloned(), vec![patch], None, Vec::new());
    Some(CopperShape { item, net, layers, patches, text_box, bounds, clearance, tied })
}

impl Surroundings<'_, '_> {
    fn first_problem(&self, piece: &Piece) -> Option<(BoardRule, Finding)> {
        let (ground, shape) = (self.ground, &piece.shape);
        if let Some(small) = &piece.too_small {
            return Some((small.rule, small.finding(ground)));
        }
        let is_broken = |keepout: &&Keepout| {
            let mut holes = piece.hole.iter();
            keepout.is_broken_by(shape) || holes.any(|hole| keepout.is_broken_by_hole(ground, hole))
        };
        if let Some(keepout) = self.keepouts.iter().find(is_broken) {
            return Some((BoardRule::ItemsNotAllowed, keepout.finding(ground, shape)));
        }
        if let Some(clash) = self.clashes(piece).min_by(by_order) {
            return Some((clash.rule, clash.finding(ground)));
        }
        let shapes = slice::from_ref(shape);
        if let Some(outside) = self.outside.as_ref().filter(|outside| edge::is_too_near(ground, outside, shapes)) {
            return Some((BoardRule::CopperEdgeClearance, edge::finding(ground, outside, shapes)));
        }
        let pair = self.hole_pairs(piece).next()?;
        Some((pair.rule, pair.finding(ground)))
    }

    fn clashes<'s>(&'s self, piece: &'s Piece) -> impl Iterator<Item = Clash<'s>> {
        let (ground, own) = (self.ground, piece.hole.as_ref());
        let of_copper = pairs::around(ground, &piece.shape, self.reach, |_| true);
        let of_hole = own.into_iter().flat_map(|hole| pairs::around_hole(ground, hole, self.reach));
        let with_board = of_copper.chain(of_hole);
        let with_new = self.others(piece).flat_map(move |other| {
            let copper = Clash::of_copper(ground, &piece.shape, &other.shape);
            let of_copper = other.hole.as_ref().and_then(|hole| Clash::of_hole(ground, &piece.shape, hole));
            let of_hole = own.and_then(|hole| Clash::of_hole(ground, &other.shape, hole));
            copper.into_iter().chain(of_copper).chain(of_hole)
        });
        with_board.filter(|clash| !self.is_replaced(piece, &clash.items())).chain(with_new)
    }

    fn hole_pairs<'s>(&'s self, piece: &'s Piece) -> impl Iterator<Item = HolePair<'s>> {
        piece.hole.iter().flat_map(|hole| {
            let with_board = holes::around(self.ground, hole).filter(|pair| !self.is_replaced(piece, &pair.items()));
            let of_others = self.others(piece).filter_map(|other| other.hole.as_ref());
            with_board.chain(of_others.filter_map(|other| HolePair::of(self.ground, hole, other)))
        })
    }

    fn is_replaced(&self, piece: &Piece, items: &[BoardItem; 2]) -> bool {
        items.iter().any(|item| *item != piece.shape.item && self.replaced.contains(item))
    }

    /// The other new pieces around this one.
    fn others<'s>(&'s self, piece: &'s Piece) -> impl Iterator<Item = &'s Piece<'s>> {
        let Bounds { min, max } = piece.shape.bounds.grown(self.reach);
        let near = self.places.locate_in_envelope_intersecting(AABB::from_corners([min.x, min.y], [max.x, max.y]));
        near.map(|place| &self.pieces[place.data]).filter(|other| other.shape.item != piece.shape.item)
    }
}

/// What touches comes first, then holes, then distances.
fn by_order(a: &Clash, b: &Clash) -> Ordering {
    let rank = |clash: &Clash| match clash.rule {
        BoardRule::Clearance if clash.gap > 0.0 => 2,
        BoardRule::Clearance | BoardRule::ShortingItems | BoardRule::TracksCrossing => 0,
        BoardRule::HoleClearance => 1,
        _ => 3,
    };
    rank(a).cmp(&rank(b)).then(a.gap.total_cmp(&b.gap)).then_with(|| a.items().cmp(&b.items()))
}
