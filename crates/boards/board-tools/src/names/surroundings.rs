use allsmith_copper_geometry::{RegionMap, distance};
use allsmith_electronics_model::{Bounds, Layer, Pad, Patch, Point, Region, Side};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, Outline, PlacedFootprint};
use rstar::{
    AABB, RTree,
    primitives::{GeomWithData, Rectangle},
};

use super::name::{Name, Spot};

/// From a name to pads, holes and other print (A797).
pub const GAP: i64 = 150_000;
/// From a name to the edge. A board may be cut that far beside it (A922).
const GAP_TO_EDGE: i64 = 200_000;

type Tree<T> = RTree<GeomWithData<Rectangle<[i64; 2]>, T>>;

/// One side of a board, with all on it that decides whether a name can be read.
pub struct Surroundings {
    /// Pads, holes, print and the edge, each with the distance that names keep from it.
    things: Tree<(Patch, i64)>,
    /// Where other names stand that do not move.
    names: Tree<(BoardItem, Patch)>,
    bodies: Tree<(FootprintOwner, Patch)>,
    /// What components take up here, bodies and pads. Those without a reference are not among them, because nobody
    /// takes a name for theirs.
    rooms: Tree<(FootprintOwner, Patch)>,
    /// The holes of vias below the solder mask. Letters are printed there, but they are harder to read.
    vias: Tree<Patch>,
    /// `None` as long as the board has no edge.
    board: Option<RegionMap>,
}

impl Surroundings {
    pub fn new(state: &BoardState, side: Side, names: &[Name]) -> Self {
        let placed = || state.footprints.iter().map(AsRef::as_ref).filter(|placed| placed.is_placed);
        let mut things: Vec<Patch> = placed().flat_map(|placed| of_component(state, placed, side)).collect();
        things.extend(on_board(state, side));
        let openings = &state.board.openings;
        let vias = state.board.vias.iter().filter(|via| via.reaches(side.copper()));
        let mut holes = Vec::new();
        if openings.covers_vias[usize::from(side == Side::Back)] {
            holes.extend(vias.map(|via| Patch::disc(via.at, via.hole.nm() / 2)));
        } else {
            let radius = |diameter: i64| (diameter / 2 + openings.mask_margin.nm()).max(0);
            things.extend(vias.map(|via| Patch::disc(via.at, radius(via.diameter.nm()))));
        }
        let mut things: Vec<_> = things.into_iter().map(|thing| (thing, GAP)).collect();
        things.extend(rings(state).flat_map(|ring| edges(ring)).map(|edge| (edge, GAP_TO_EDGE)));
        let standing = placed().filter(|placed| placed.side == side);
        let bodies = standing.map(|placed| (placed.owner, on_board_from(placed, body(placed))));
        let rooms = placed().filter(|placed| !placed.reference.is_empty());
        let rooms = rooms.filter_map(|placed| Some((placed.owner, on_board_from(placed, room(placed, side)?))));
        Self {
            things: tree(things, |(thing, _)| thing),
            names: tree(names.iter().map(|name| (name.item(), name.printed.clone())), |(_, name)| name),
            bodies: tree(bodies, |(_, body)| body),
            rooms: tree(rooms, |(_, room)| room),
            vias: tree(holes, |hole| hole),
            board: inside(state),
        }
    }

    /// Whether a name can be read as it stands now.
    pub fn is_readable(&self, name: &Name) -> bool {
        let here = name.here();
        here.own == name.own && self.is_free(name, &here)
    }

    /// Whether a name could be read here, as far as that depends on what stays where it is.
    pub fn is_free(&self, name: &Name, spot: &Spot) -> bool {
        let is_inside = |corner: &Point| self.board.as_ref().is_none_or(|board| board.at(*corner).is_some());
        let touches = |thing: &Patch, gap: i64| distance(thing, &spot.surface) < gap as f64;
        // Who looks for a component that lies below another one has to take that one off first, for the name as well.
        let hides = |owner: FootprintOwner, body: &Patch| {
            distance(body, &spot.surface) == 0.0
                && (owner == name.of.owner || distance(body, &Patch::disc(name.of.at, 0)) > 0.0)
        };
        spot.surface.core.iter().all(is_inside)
            && !near(&self.things, spot.bounds, GAP_TO_EDGE).any(|(thing, gap)| touches(thing, *gap))
            && !near(&self.names, spot.bounds, GAP).any(|(item, other)| *item != name.item() && touches(other, GAP))
            && !near(&self.bodies, spot.bounds, 0).any(|(owner, body)| hides(*owner, body))
    }

    pub fn vias_below(&self, spot: &Spot) -> usize {
        near(&self.vias, spot.bounds, 0).filter(|hole| distance(hole, &spot.surface) == 0.0).count()
    }

    /// How far it is from here to the nearest component other than its own, but never more than `reach`.
    pub fn next_component(&self, name: &Name, spot: &Spot, reach: i64) -> f64 {
        let others = near(&self.rooms, spot.bounds, reach).filter(|(owner, _)| *owner != name.of.owner);
        others.map(|(_, room)| distance(room, &spot.surface)).fold(reach as f64, f64::min)
    }
}

/// What a component takes up on this side, seen from its footprint: its body, its pads and what is printed for it.
pub fn room(placed: &PlacedFootprint, side: Side) -> Option<Bounds> {
    let footprint = &placed.footprint;
    let printed = footprint.drawings.iter().filter(|drawing| placed.layer(drawing.layer) == Layer::Print(side));
    let printed = printed.filter_map(|drawing| Bounds::around(&drawing.patches()));
    let pads = footprint.pads.iter().filter(|pad| placed.layers(pad.layers).contains(Layer::Copper(side.copper())));
    let pads = pads.filter_map(|pad| Bounds::around(&pad.patches()));
    let body = (placed.side == side).then(|| body(placed));
    printed.chain(pads).chain(body).reduce(Bounds::and)
}

/// The rectangle on the board that these bounds of a footprint become.
pub fn on_board_from(placed: &PlacedFootprint, own: Bounds) -> Patch {
    let frame = placed.frame();
    Patch::polygon(own.corners().map(|corner| frame.point(corner)).to_vec())
}

/// Around the body as it is drawn, otherwise around the courtyard or the pads.
fn body(placed: &PlacedFootprint) -> Bounds {
    let footprint = &placed.footprint;
    let drawn = |layer: Layer| {
        let on_layer = footprint.drawings.iter().filter(move |drawing| drawing.layer == layer);
        Bounds::of(on_layer.flat_map(|drawing| drawing.shape.path()))
    };
    let pads = || Bounds::around(&footprint.pads.iter().flat_map(Pad::patches).collect::<Vec<_>>());
    let drawn = [Layer::Body(Side::Front), Layer::Courtyard(Side::Front)].into_iter().find_map(drawn);
    drawn.or_else(pads).unwrap_or(Bounds { min: Point::ORIGIN, max: Point::ORIGIN })
}

/// Its pads and holes, and what is printed for it apart from its reference and value.
fn of_component(state: &BoardState, placed: &PlacedFootprint, side: Side) -> Vec<Patch> {
    let mut found = Vec::new();
    for pad in placed.pads() {
        if pad.layers.contains(Layer::Mask(side)) {
            let opening = pad.pad.mask_opening(&state.board.openings);
            found.extend(opening.patches.iter().map(|patch| patch.placed(&pad.frame)));
        }
        if pad.layers.contains(Layer::Copper(side.copper())) {
            found.extend(pad.copper);
        }
        found.extend(pad.hole);
    }
    let texts = placed.written().filter(|(item, _)| !matches!(item, BoardItem::Caption { .. }));
    let texts = texts.map(|(_, text)| (text.layer, text.patches(&placed.reference, &placed.value)));
    let seen = placed.drawings().chain(texts).filter(|(layer, _)| prevents_print(*layer, side));
    found.extend(seen.flat_map(|(_, patches)| patches));
    found
}

/// Drawings and texts that belong to no component.
fn on_board(state: &BoardState, side: Side) -> impl Iterator<Item = Patch> {
    let drawings = state.board.drawings.iter().map(|drawn| (drawn.drawing.layer, drawn.drawing.patches()));
    let texts = state.board.texts.iter().map(|written| (written.text.layer, written.text.patches("", "")));
    drawings.chain(texts).filter(move |(layer, _)| prevents_print(*layer, side)).flat_map(|(_, patches)| patches)
}

/// Nobody prints where the solder mask is open.
fn prevents_print(layer: Layer, side: Side) -> bool {
    layer == Layer::Print(side) || layer == Layer::Mask(side)
}

fn inside(state: &BoardState) -> Option<RegionMap> {
    let mut rings = rings(state).cloned();
    Some(RegionMap::new(&[Region { outline: rings.next()?, holes: rings.collect() }]))
}

/// The edge of the board, then its cutouts.
fn rings(state: &BoardState) -> impl Iterator<Item = &Vec<Point>> {
    let closed = match &state.outline {
        Outline::Closed { edge, cutouts } => Some([edge].into_iter().chain(cutouts)),
        Outline::Missing { .. } => None,
    };
    closed.into_iter().flatten()
}

fn edges(ring: &[Point]) -> impl Iterator<Item = Patch> {
    ring.iter().zip(ring.iter().cycle().skip(1)).map(|(from, to)| Patch::line(*from, *to, 0))
}

fn tree<T>(things: impl IntoIterator<Item = T>, patch: impl Fn(&T) -> &Patch) -> Tree<T> {
    let boxed = things.into_iter().filter_map(|thing| {
        let Bounds { min, max } = patch(&thing).bounds()?;
        Some(GeomWithData::new(Rectangle::from_corners([min.x, min.y], [max.x, max.y]), thing))
    });
    RTree::bulk_load(boxed.collect())
}

fn near<T>(tree: &Tree<T>, bounds: Bounds, reach: i64) -> impl Iterator<Item = &T> {
    let Bounds { min, max } = bounds.grown(reach);
    let around = AABB::from_corners([min.x, min.y], [max.x, max.y]);
    tree.locate_in_envelope_intersecting(around).map(|found| &found.data)
}
