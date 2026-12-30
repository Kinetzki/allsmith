//! Sets a shape down on a footprint and rates how well it fits there. Lengths are in millimetres.

use std::collections::HashMap;

use allsmith_electronics_model::{Bounds, Footprint, Layer, Patch, Point, Shape, Side};

use crate::{
    contacts::{Contacts, Purpose, Rectangles},
    extent::{Extent, moved},
    solid::{GRID, Piece, Solid},
    turns::quarter_turns,
};

/// Places whose scores differ by less than this are equally good.
pub const SAME: f64 = 1e-4;
/// What lies at most this far above the board is a foot on it.
const FEET: f64 = 0.05;
/// How far a pin can reach beyond its hole and still belong to it.
const PLAY: f64 = 0.05;
/// Where pins are cut to find them, above the lowest corner of the shape. Some are longer than others, and some pegs are
/// very short.
const CUTS: [f64; 6] = [0.2, 0.5, 1.5, 2.5, 3.5, 4.5];
/// A cut is no higher than this part of the height.
const PINS_IN_HEIGHT: f64 = 0.25;
const SHORTEST_PIN: f64 = 0.3;
/// Longer pins are rare, and each further millimetre counts against them, up to a limit.
const USUAL_PIN: f64 = 3.5;
const TOO_LONG: f64 = 0.1;
const MOST_TOO_LONG: f64 = 0.3;
const NO_PINS: f64 = 0.5;
/// How much it counts against a part that it lies on the board although it could have pins.
const RATHER_PINS: f64 = 0.2;
/// How much it counts that a part with pins stands above the board.
const ABOVE: f64 = 0.1;
/// A pad with this part of it covered has its foot.
const COVERED: f64 = 0.12;
/// Half the width of a foot that is only a line or a point.
const EDGE: f64 = 0.025;
/// How much it counts that a part without pins stands on as much of itself as possible.
const FOOTING: f64 = 0.1;
/// How much each millimetre counts that the feet are beside the middles of their pads on average, and up to how many.
const BESIDE: f64 = 0.2;
const MOST_BESIDE: f64 = 1.0;
/// Pins can have a kink that holds them in their holes, and screws a head below the board. The shape is cut this far above
/// it to see that only pins go on there.
const KINKS: [f64; 4] = [0.4, 0.8, 1.2, 1.6];
/// How far they can reach beyond their holes there, because pegs are often drawn a little wider than theirs.
const TIGHT: f64 = 0.2;
/// How much it counts that the outline covers the drawn one, and that its sides lie on the drawn ones.
const COVERS: f64 = 1.5;
const SIDES: f64 = 0.5;
/// Two sides this far apart have nothing to do with each other, as a part of the drawing and in millimetres.
const SIDE_IN_SIZE: f64 = 0.1;
const SIDE: [f64; 2] = [0.1, 1.0];
/// Moves in one direction that differ by less than this are the same.
const NEAR: f64 = 0.1;
/// So many of the outermost places from each end are enough to find the move that brings a row onto another one.
const OUTERMOST: usize = 24;
const MOST_VOTES: usize = 3;

/// What a footprint offers a shape to stand on.
pub struct Ground {
    contacts: Contacts,
    /// Around the body, or around its courtyard if no body is drawn.
    drawn: Option<Extent>,
}

/// A shape with one of its sides up.
pub struct Standing {
    solid: Solid,
    /// The lowest corner first.
    corners: Vec<[f64; 3]>,
    around: Extent,
    low: f64,
    high: f64,
    pins: Vec<Cut>,
    /// The feet at each height that was asked for, and what a cut there goes through.
    feet: HashMap<i64, [Vec<Piece>; 2]>,
    cuts: HashMap<i64, Vec<Piece>>,
}

struct Cut {
    height: f64,
    pins: Vec<Piece>,
}

/// What of a part goes to its pads.
#[derive(Debug, Clone, Copy, Default)]
struct Use {
    /// The pads that have their pin or foot, those that do so halfway as a half.
    pads: f64,
    /// How many of them should have one.
    needed: usize,
    /// The pins or feet that are on a pad, and all of them.
    held: f64,
    all: usize,
    /// The sum of the ways from the middles of pads to those of their feet.
    beside: [f64; 2],
}

/// How well a shape fits where it stands.
#[derive(Debug, Clone, Copy, Default)]
pub struct Fit {
    pub score: f64,
    /// The height of the shape that lies on the board, and how it is moved.
    pub seat: f64,
    pub way: [f64; 2],
}

impl Use {
    fn worth(&self) -> f64 {
        self.pads * (1.0 + share(self.held, self.all))
    }
}

impl Ground {
    /// Seen from this side of the board.
    pub fn of(footprint: &Footprint, side: Side) -> Self {
        let (contacts, drawn) = (Contacts::of(footprint, side), drawn(footprint, side));
        match side {
            Side::Front => Self { contacts, drawn },
            Side::Back => Self { contacts: contacts.mirrored(), drawn: drawn.map(|drawn| drawn.mirrored()) },
        }
    }

    /// Against the clock.
    pub fn turned(&self, quarters: usize) -> Self {
        let turned = |drawn: Extent| {
            Extent::at(quarter_turns(drawn.low, quarters)).and(Extent::at(quarter_turns(drawn.high, quarters)))
        };
        Self { contacts: self.contacts.turned(quarters), drawn: self.drawn.map(turned) }
    }

    pub fn has_holes(&self) -> bool {
        !self.contacts.holes.is_empty()
    }

    pub fn best(&self, shape: &mut Standing) -> Fit {
        let mut best: Option<Fit> = None;
        let mut take = |fit: Option<Fit>| {
            if let Some(fit) = fit
                && best.is_none_or(|best| fit.score > best.score + SAME)
            {
                best = Some(fit);
            }
        };
        let contacts = &self.contacts;
        let around = if contacts.pads.is_empty() { &contacts.holes } else { &contacts.pads };
        let (low, outline) = (shape.low, shape.around);
        for way in self.ways(&shape.feet(low)[0], around, outline) {
            take(self.rate(shape, None, way));
        }
        if self.has_holes() {
            for cut in 0..shape.pins.len() {
                for way in self.ways(&shape.pins[cut].pins, &contacts.holes, shape.around) {
                    take(self.rate(shape, Some(cut), way));
                }
            }
        }
        best.unwrap_or_default()
    }

    /// Where the shape can be moved: in each direction by itself what brings the middle of all pieces onto that of the
    /// pads, most of the pieces onto pads, or the outline onto the drawn one, with its middle or with one of its sides.
    /// The middle comes first, so that a shape that fits nowhere stands there.
    fn ways(&self, pieces: &[Piece], pads: &Rectangles, around: Extent) -> Vec<[f64; 2]> {
        let all = |extents: &mut dyn Iterator<Item = Extent>| extents.reduce(Extent::and);
        let of_pieces = all(&mut pieces.iter().map(|piece| piece.around));
        let of_pads = all(&mut pads.iter().map(|pad| pad.around));
        let [across, along] = [0, 1].map(|axis| {
            let middles = |extents: &mut dyn Iterator<Item = [f64; 2]>| extents.map(|at| at[axis]).collect();
            let mut moves = Vec::new();
            if let (Some(from), Some(to)) = (of_pieces, of_pads) {
                moves.push(to.middle()[axis] - from.middle()[axis]);
            }
            moves.extend(votes(
                middles(&mut pieces.iter().map(|piece| piece.around.middle())),
                middles(&mut pads.iter().map(|pad| pad.middle)),
            ));
            if let Some(drawn) = self.drawn {
                let (low, high) = (drawn.low[axis] - around.low[axis], drawn.high[axis] - around.high[axis]);
                moves.extend([low.midpoint(high), low, high]);
            }
            if moves.is_empty() {
                moves.push(-around.middle()[axis]);
            }
            let mut kept: Vec<f64> = Vec::new();
            for way in moves {
                if kept.iter().all(|other| (other - way).abs() > NEAR / 10.0) {
                    kept.push(way);
                }
            }
            kept
        });
        across.iter().flat_map(|x| along.iter().map(|y| [*x, *y])).collect()
    }

    /// `cut` is where the pins of the shape are looked for. Without it, it lies on the board with its lowest corners.
    /// `None` if no pin meets a hole, because only pins bring a shape into the board.
    fn rate(&self, shape: &mut Standing, cut: Option<usize>, way: [f64; 2]) -> Option<Fit> {
        let contacts = &self.contacts;
        let (pins, seat) = match cut {
            Some(cut) => {
                let Cut { height, pins } = &shape.pins[cut];
                let (pins, height) = (self.pins(pins, way), *height);
                if pins.held == 0.0 {
                    return None;
                }
                (pins, self.seat(shape, height, way))
            }
            None => (self.pins(&[], way), shape.low),
        };
        let feet = if contacts.pads.is_empty() {
            Use::default()
        } else {
            let [one, other] = shape.feet(seat).each_ref().map(|feet| self.feet(feet, way));
            if other.worth() > one.worth() + SAME { other } else { one }
        };
        let used = share(pins.pads + feet.pads, pins.needed + feet.needed);
        let held = share(pins.held + feet.held, pins.all + feet.all);
        let outline = self.drawn.map_or(0.0, |drawn| like(shape.around.moved(way), drawn));
        let stand = if self.has_holes() {
            ABOVE * (shape.high - seat) / (shape.high - shape.low).max(GRID)
        } else {
            let around = shape.feet(seat)[0].iter().map(|foot| foot.around).reduce(Extent::and);
            FOOTING * around.map_or(0.0, |around| around.area()) / shape.around.area().max(GRID)
        };
        let reach = seat - shape.low;
        let missing = if reach > SHORTEST_PIN {
            0.0
        } else if pins.needed > 0 {
            NO_PINS
        } else if contacts.purposes.contains(&Purpose::PinOrFoot) {
            RATHER_PINS
        } else {
            0.0
        };
        let too_long = (TOO_LONG * (reach - USUAL_PIN)).clamp(0.0, MOST_TOO_LONG);
        let beside = if feet.pads > 0.0 { feet.beside[0].hypot(feet.beside[1]) / feet.pads } else { 0.0 };
        // A pin without a hole is worse than a hole without a pin.
        let good = used * (1.0 + held * held) + outline + stand;
        Some(Fit { score: good - missing - too_long - BESIDE * beside.min(MOST_BESIDE), seat, way })
    }

    fn pins(&self, pins: &[Piece], way: [f64; 2]) -> Use {
        let mut uses = Use { all: pins.len(), ..Use::default() };
        let mut has_pin = vec![0.0; self.contacts.holes.len()];
        for pin in pins {
            let middle = moved(pin.around.middle(), way);
            let Some(hole) = pin.on(&self.contacts.holes, way) else { continue };
            let Some(drill) = self.contacts.drills.under(middle, PLAY).find(|drill| drill.number == hole) else {
                continue;
            };
            uses.held += 1.0;
            has_pin[hole] = f64::max(has_pin[hole], 1.0 - 0.5 * drill.beside(middle).min(1.0));
        }
        let holes = || has_pin.iter().zip(&self.contacts.purposes);
        let has_some = holes().any(|(has, purpose)| *has > 0.0 && *purpose == Purpose::PinOrFoot);
        for (has, _) in holes().filter(|(_, purpose)| match purpose {
            Purpose::Pin => true,
            Purpose::PinOrFoot => has_some,
            Purpose::Peg => false,
        }) {
            uses.pads += has;
            uses.needed += 1;
        }
        uses
    }

    fn feet(&self, feet: &[Piece], way: [f64; 2]) -> Use {
        let pads = &self.contacts.pads;
        let mut uses = Use { all: feet.len(), needed: pads.len(), ..Use::default() };
        let mut covered = vec![0.0; pads.len()];
        for foot in feet {
            let foot = foot.around.moved(way).widened(EDGE);
            let mut held: f64 = 0.0;
            for pad in pads.near(foot) {
                let both = foot.shared_area(&pad.around);
                held = held.max(both / foot.area());
                let part = both / pad.around.area();
                covered[pad.number] += part;
                let (from, to) = (pad.around.middle(), foot.middle());
                let weight = (part / COVERED).min(1.0);
                [0, 1].into_iter().for_each(|axis| uses.beside[axis] += weight * (to[axis] - from[axis]));
            }
            uses.held += held;
        }
        uses.pads = covered.iter().map(|covered| (covered / COVERED).min(1.0)).sum();
        uses
    }

    /// The lowest corner above the cut that is not in a hole. That one lies on the board, unless nothing but pins go on
    /// above it.
    fn seat(&self, shape: &mut Standing, cut: f64, way: [f64; 2]) -> f64 {
        let drills = &self.contacts.drills;
        let is_in_hole = |at: [f64; 2], play: f64| drills.under(moved(at, way), play).next().is_some();
        let mut seat = None;
        let (mut from, high) = (cut, shape.high);
        loop {
            let above = &shape.corners[shape.corners.partition_point(|corner| corner[2] <= from)..];
            let Some(outside) = above.iter().find(|[x, y, _]| !is_in_hole([*x, *y], PLAY)).map(|corner| corner[2])
            else {
                break;
            };
            seat = Some(outside);
            let only_pins = KINKS.iter().map(|kink| outside + kink).filter(|height| *height < high).find(|height| {
                let pieces = shape.cut(*height);
                !pieces.is_empty()
                    && pieces.iter().all(|piece| piece.points.iter().all(|point| is_in_hole(*point, TIGHT)))
            });
            match only_pins {
                Some(height) => from = height,
                None => break,
            }
        }
        seat.unwrap_or(shape.low)
    }
}

impl Standing {
    /// `None` for a shape without corners.
    pub fn new(solid: Solid, has_holes: bool) -> Option<Self> {
        let corners = solid.corners_by_height();
        let (low, high) = (corners.first()?[2], corners.last()?[2]);
        let around = Extent::around(corners.iter().map(|[x, y, _]| [*x, *y]))?;
        let mut pins: Vec<Cut> = Vec::new();
        for height in CUTS {
            let height = low + height.min(PINS_IN_HEIGHT * (high - low));
            if has_holes && pins.last().is_none_or(|last| height > last.height + SAME) {
                pins.push(Cut { height, pins: solid.cut(height) });
            }
        }
        Some(Self { solid, corners, around, low, high, pins, feet: HashMap::new(), cuts: HashMap::new() })
    }

    /// First what hangs together, then the faces.
    fn feet(&mut self, height: f64) -> &[Vec<Piece>; 2] {
        let solid = &self.solid;
        let (low, high) = (height - GRID, height + FEET);
        let feet = || [solid.between(low, high), solid.faces_between(low, high)];
        self.feet.entry((height / GRID).round() as i64).or_insert_with(feet)
    }

    fn cut(&mut self, height: f64) -> &[Piece] {
        let solid = &self.solid;
        self.cuts.entry((height / GRID).round() as i64).or_insert_with(|| solid.cut(height))
    }
}

impl Piece {
    /// The pad on which all of it lies.
    fn on(&self, pads: &Rectangles, way: [f64; 2]) -> Option<usize> {
        let first = moved(self.points[0], way);
        let mut pads = pads.under(first, PLAY);
        pads.find(|pad| self.points.iter().all(|point| pad.covers(moved(*point, way), PLAY))).map(|pad| pad.number)
    }
}

/// The moves that bring most of one row onto another one, the best first.
fn votes(from: Vec<f64>, to: Vec<f64>) -> Vec<f64> {
    let (from, to) = (outermost(from), outermost(to));
    let mut moves: Vec<[f64; 2]> =
        from.iter().flat_map(|[from, some]| to.iter().map(move |[to, others]| [to - from, some * others])).collect();
    moves.sort_by(|one, other| one[0].total_cmp(&other[0]));
    let near = |first: usize| {
        let near = moves[first..].iter().take_while(|[way, _]| *way <= moves[first][0] + NEAR);
        let [sum, votes] = near.fold([0.0; 2], |[sum, votes], [way, count]| [sum + way * count, votes + count]);
        [sum / votes, votes]
    };
    let mut found: Vec<[f64; 2]> = (0..moves.len()).map(near).collect();
    found.sort_by(|one, other| other[1].total_cmp(&one[1]));
    let mut best: Vec<f64> = Vec::new();
    for [way, _] in found {
        if best.len() < MOST_VOTES && best.iter().all(|other| (other - way).abs() > NEAR) {
            best.push(way);
        }
    }
    best
}

/// Places in a row, each with how often it occurs.
fn outermost(mut row: Vec<f64>) -> Vec<[f64; 2]> {
    row.sort_by(f64::total_cmp);
    let mut places: Vec<[f64; 2]> = Vec::new();
    for place in row {
        match places.last_mut() {
            Some([last, count]) if place - *last <= NEAR / 5.0 => *count += 1.0,
            _ => places.push([place, 1.0]),
        }
    }
    if places.len() > 2 * OUTERMOST {
        places.drain(OUTERMOST..places.len() - OUTERMOST);
    }
    places
}

/// How much an outline is like the drawn one.
fn like(outline: Extent, drawn: Extent) -> f64 {
    let sides = [0, 1].map(|axis| {
        let (long, drawn_long) = (outline.size()[axis], drawn.size()[axis]);
        // A side of something that is twice as long or half as long only happens to lie on the drawn one.
        let alike = (2.0 * long.min(drawn_long) / long.max(drawn_long).max(GRID) - 1.0).max(0.0);
        let wide = (SIDE_IN_SIZE * drawn_long).clamp(SIDE[0], SIDE[1]);
        let near = |one: [f64; 2], other: [f64; 2]| (1.0 - (one[axis] - other[axis]).abs() / wide).max(0.0);
        alike * (near(outline.low, drawn.low) + near(outline.high, drawn.high))
    });
    COVERS * outline.shared_with(&drawn) + SIDES * (sides[0] + sides[1]) / 4.0
}

fn drawn(footprint: &Footprint, side: Side) -> Option<Extent> {
    let around = |shape: &Shape| match shape {
        Shape::Circle { center, radius } => Patch::disc(*center, radius.nm()).bounds(),
        _ => Bounds::of(shape.path()),
    };
    let on = |layer: Layer| {
        let drawings = footprint.drawings.iter().filter(|drawing| drawing.layer == layer);
        drawings.filter_map(|drawing| around(&drawing.shape)).reduce(Bounds::and)
    };
    let bounds = on(Layer::Body(side)).or_else(|| on(Layer::Courtyard(side)))?;
    let [low, high] = [bounds.min, bounds.max].map(Point::mm);
    Some(Extent { low, high })
}

fn share(part: f64, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part / whole as f64 }
}
