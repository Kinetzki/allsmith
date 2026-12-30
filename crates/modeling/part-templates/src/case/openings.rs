//! Where the walls and the ledge give way to what stands on the board.

use allsmith_doc_model::Point2;
use allsmith_sketch_outline::points::{cross, dot, moved, way};

use super::{
    BoardComponent, BoardShape, Bulk, CaseSizes, FREE,
    edge::{Edge, places_around},
    numbers::Numbers,
    rounded_up,
    walls::LEDGE,
};
use crate::{
    drawing::Drawing,
    size::Size,
    steps::{CUT, Steps},
};

/// What ends this close to the edge of the board reaches it (A776).
const AT_EDGE: f64 = 0.5;
/// A way through the wall can be longer than the wall is thick, by this much for one that runs at 45° to it.
const SLANT: f64 = 1.5;
/// Less of the wall above an opening would break off (A904).
const LINTEL: f64 = 2.0;
/// Around what stands where the ledge would be.
const ROOM: f64 = 0.5;

/// How a component comes to the wall, on the side where it is closest to it.
pub struct Opening<'a> {
    pub component: &'a BoardComponent,
    /// How far it reaches up from the board there.
    above: Option<f64>,
    /// How far it reaches down from the board there.
    below: Option<f64>,
    /// In the middle of its width, where it comes to the edge of the board first.
    from: Point2,
    /// Out of the board.
    along: Point2,
    width: f64,
    /// From there to where it comes to the edge last.
    depth: f64,
    /// How far it stands out from the board. Below 0 it ends before the edge.
    out: f64,
}

/// How one box of a component comes to the edge of the board on one side.
struct Reach {
    height: f64,
    /// Along the edge, seen from the place of the component.
    sides: [f64; 2],
    /// Where the edge comes first, and last.
    edge: [f64; 2],
    out: f64,
}

impl<'a> Opening<'a> {
    /// None for something without a body, or beside the board.
    pub fn new(component: &'a BoardComponent, edge: &Edge) -> Option<Self> {
        let sides = component.ways().into_iter().filter_map(|along| Self::towards(component, along, edge));
        // On two sides that are about as close, the first one is the more likely one.
        sides.reduce(|best, other| if other.out > best.out + AT_EDGE / 2.0 { other } else { best })
    }

    fn towards(component: &'a BoardComponent, along: Point2, edge: &Edge) -> Option<Self> {
        let reach = |bulk: Option<Bulk>| Reach::new(component, &bulk?, along, edge);
        let both = [reach(component.above), reach(component.below)];
        let out = both.iter().flatten().map(|reach| reach.out).reduce(f64::max)?;
        // The pins of a plug may end long before the plug itself does.
        let [above, below] = both.map(|reach| reach.filter(|reach| reach.out > out - AT_EDGE));
        let there = || above.iter().chain(&below);
        let least = |place: fn(&Reach) -> f64| there().map(place).fold(f64::INFINITY, f64::min);
        let most = |place: fn(&Reach) -> f64| there().map(place).fold(f64::NEG_INFINITY, f64::max);
        let (left, right) = (least(|reach| reach.sides[0]), most(|reach| reach.sides[1]));
        let (first, last) = (least(|reach| reach.edge[0]), most(|reach| reach.edge[1]));
        let middle = moved(component.at, across(along), (left + right) / 2.0);
        Some(Self {
            component,
            above: above.map(|reach| reach.height),
            below: below.map(|reach| reach.height),
            from: moved(middle, along, first),
            along,
            width: right - left,
            depth: last - first,
            out,
        })
    }

    pub fn is_at_edge(&self) -> bool {
        self.out >= -AT_EDGE
    }

    /// Whether it stands in the wall. Then it can only be put into the case from above.
    pub fn is_in_wall(&self, gap: f64) -> bool {
        self.out > gap - FREE
    }

    /// Whether a place beside the board is in front of the component.
    pub fn has_room_at(&self, place: Point2, opening: f64) -> bool {
        let to_place = way(self.from, place);
        dot(to_place, self.along) >= 0.0 && dot(to_place, across(self.along)).abs() <= self.width / 2.0 + opening
    }

    pub fn cut(&self, numbers: &Numbers<'_>, sizes: &CaseSizes) -> Cut {
        let beyond = |height: f64, room: &str| format!("min({} + $opening, {room})", rounded_up(height));
        let up = self.above.map(|height| beyond(height, "$above"));
        let down = self.below.map(|height| beyond(height, "$below"));
        let is_on_both_sides = up.is_some() && down.is_some();
        let beside_board = if is_on_both_sides { "$board" } else { "min($opening, $board)" }.to_owned();
        let sum = |parts: [Option<String>; 3]| parts.into_iter().flatten().collect::<Vec<_>>().join(" + ");
        let bottom = down.as_ref().map_or_else(|| format!("$board - {beside_board}"), |down| format!("-{down}"));
        let to_lid = match &down {
            Some(_) => sum([down.clone(), Some("$board".to_owned()), Some("$above".to_owned())]),
            None => sum([Some(beside_board.clone()), Some("$above".to_owned()), None]),
        };
        let height = numbers.size(&sum([down, Some(beside_board), up]));
        let bottom = numbers.size(&bottom);

        let is_open_above = self.is_in_wall(sizes.gap)
            || self.above.is_some_and(|height| sizes.above - height - sizes.opening < LINTEL);
        let is_at_lip = bottom.value + height.value > numbers.size("$board + $above - $lip").value;
        Cut {
            name: format!("Opening for {}", self.component.short_name()),
            from: moved(self.from, self.along, -AT_EDGE),
            along: self.along,
            width: numbers.size(&format!("{} + 2 * $opening", rounded_up(self.width))),
            length: numbers.size(&format!("{} + {SLANT} * ($gap + $wall)", rounded_up(self.depth + AT_EDGE))),
            bottom,
            height: (!is_open_above).then_some(height),
            in_lid: (is_open_above || is_at_lip).then(|| numbers.size(&to_lid)),
        }
    }
}

impl Reach {
    fn new(component: &BoardComponent, bulk: &Bulk, along: Point2, edge: &Edge) -> Option<Self> {
        let corners = component.corners(bulk, 0.0).map(|corner| way(component.at, corner));
        let range = |axis: Point2| {
            let places = corners.map(|corner| dot(corner, axis));
            [places.into_iter().fold(f64::INFINITY, f64::min), places.into_iter().fold(f64::NEG_INFINITY, f64::max)]
        };
        let ([_, end], sides) = (range(along), range(across(along)));
        let exit = |share: f64| {
            let from = moved(component.at, across(along), sides[0] + share * (sides[1] - sides[0]));
            let exits: Vec<f64> = edge.exits(from, along).collect();
            // The last one that it reaches, or else the next one ahead.
            let reached = exits.iter().copied().filter(|exit| *exit <= end + AT_EDGE).reduce(f64::max);
            reached.or_else(|| exits.into_iter().reduce(f64::min))
        };
        let exits: Vec<f64> = [0.02, 0.5, 0.98].into_iter().filter_map(exit).collect();
        let edge = [exits.iter().copied().reduce(f64::min)?, exits.iter().copied().reduce(f64::max)?];
        Some(Self { height: bulk.height, sides, edge, out: end - edge[0] })
    }
}

/// What is cut out of the wall for an opening, and out of the lip of the lid if that is in the way.
pub struct Cut {
    name: String,
    from: Point2,
    along: Point2,
    width: Size,
    length: Size,
    bottom: Size,
    /// None where the wall is open up to the lid.
    height: Option<Size>,
    in_lid: Option<Size>,
}

impl Cut {
    pub fn in_case(&self, case: &mut Steps) {
        match &self.height {
            Some(height) => case.up(&self.name, self.outline(), height.clone(), CUT),
            None => case.cut_above(&self.name, self.outline()),
        }
    }

    pub fn in_lid(&self, lid: &mut Steps) {
        if let Some(height) = &self.in_lid {
            lid.up(&self.name, self.outline(), height.clone(), CUT);
        }
    }

    fn outline(&self) -> Drawing {
        Drawing::on_board(self.bottom.clone()).ahead(self.from, self.along, &self.width, &self.length)
    }

    /// Whether the other one takes all of it away.
    pub fn is_within(&self, other: &Self) -> bool {
        const SAME: f64 = 0.01;
        let (length, half) = (self.length.value, self.width.value / 2.0);
        let corners = [[0.0, -half], [length, -half], [length, half], [0.0, half]];
        let is_in_other = |[ahead, aside]: &Point2| {
            let place = moved(moved(self.from, self.along, *ahead), across(self.along), *aside);
            let to_place = way(other.from, place);
            let [ahead, aside] = [other.along, across(other.along)].map(|axis| dot(to_place, axis));
            (-SAME..=other.length.value + SAME).contains(&ahead) && aside.abs() <= other.width.value / 2.0 + SAME
        };
        let top = |cut: &Self| cut.height.as_ref().map_or(f64::INFINITY, |height| cut.bottom.value + height.value);
        corners.iter().all(is_in_other)
            && self.bottom.value >= other.bottom.value - SAME
            && top(self) <= top(other) + SAME
    }
}

/// Where the ledge gives way to something below the board.
pub struct Room {
    name: String,
    corners: [Point2; 4],
}

impl Room {
    pub fn in_case(&self, case: &mut Steps, numbers: &Numbers<'_>) {
        let outline = Drawing::on_board(numbers.size("-$below")).polygon(self.corners);
        case.up(&self.name, outline, numbers.size("$below"), CUT);
    }

    fn holds(&self, place: Point2) -> bool {
        let next = self.corners.iter().cycle().skip(1);
        self.corners.iter().zip(next).all(|(start, end)| cross(way(*start, *end), way(*start, place)) > -1e-6)
    }
}

/// One for each component that needs one, unless it stands in that of another one.
pub fn rooms(board: &BoardShape, edge: &Edge, sizes: &CaseSizes) -> Vec<Room> {
    let mut rooms: Vec<Room> = Vec::new();
    for component in &board.components {
        let Some(below) = &component.below else { continue };
        let corners = component.corners(below, ROOM);
        let is_on_ledge = |place: Point2| {
            let ledge_and_wall = 0.01 - LEDGE..sizes.gap + sizes.wall - 0.01;
            ledge_and_wall.contains(&edge.outside(place)) && !rooms.iter().any(|room| room.holds(place))
        };
        if places_around(corners).any(is_on_ledge) {
            rooms.push(Room { name: format!("Room for {}", component.short_name()), corners });
        }
    }
    rooms
}

/// To the left of a way.
fn across([x, y]: Point2) -> Point2 {
    [-y, x]
}
