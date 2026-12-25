use allsmith_electronics_model::{Bounds, Point};

use crate::{
    ground::Ground,
    parts::{Part, Pose},
    pulls::{Member, Pull},
};

/// Where a part stands, in how many quarter turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub at: Point,
    pub turn: usize,
}

/// The parts on their way to their places.
pub struct Layout {
    pub ground: Ground,
    pub parts: Vec<Part>,
    pub pulls: Vec<Pull>,
    /// The pulls on each part.
    pub pulls_of: Vec<Vec<usize>>,
    pub places: Vec<Place>,
    /// Whether it has an exact place, which others have to respect.
    pub is_settled: Vec<bool>,
}

impl Layout {
    pub fn new(ground: Ground, parts: Vec<Part>, pulls: Vec<Pull>) -> Self {
        let mut pulls_of = vec![Vec::new(); parts.len()];
        for (index, pull) in pulls.iter().enumerate() {
            for member in &pull.members {
                pulls_of[member.part].push(index);
            }
        }
        let start = Place { at: ground.bounds.center(), turn: 0 };
        let (places, is_settled) = (vec![start; parts.len()], vec![false; parts.len()]);
        Self { ground, parts, pulls, pulls_of, places, is_settled }
    }

    pub fn pose(&self, part: usize) -> &Pose {
        &self.parts[part].poses[self.places[part].turn]
    }

    /// What it takes up as a whole, with its air.
    pub fn area(&self, part: usize, place: Place) -> Bounds {
        let part = &self.parts[part];
        shifted(part.poses[place.turn].bounds.grown(part.air), place.at)
    }

    /// The pads of a member, and where its part stands. `part` stands at `place`, whatever is noted for it.
    pub fn pads(&self, member: Member, part: usize, place: Place) -> (Point, &[Point]) {
        let place = if member.part == part { place } else { self.places[member.part] };
        let pads = &self.parts[member.part].poses[place.turn].spots[member.net][..];
        (place.at, member.only.map_or(pads, |only| &pads[only..=only]))
    }

    /// How long the connections of a part are when it stands there, each by its weight.
    pub fn wires(&self, part: usize, place: Place) -> f64 {
        let pulls = self.pulls_of[part].iter().map(|pull| &self.pulls[*pull]);
        pulls.map(|pull| pull.weight * self.length(pull, part, place) as f64).sum()
    }

    /// The shortest lines between the components on a net, each by its nearest pads, along x and y. For a large net only
    /// the way from the part to the nearest pad.
    fn length(&self, pull: &Pull, part: usize, place: Place) -> i64 {
        let moving = pull.members.iter().map(|member| self.pads(*member, part, place));
        let mut pads = moving.chain(pull.fixed.iter().map(|pads| (Point::ORIGIN, &pads[..])));
        if pull.is_large() {
            let Some(own) = pull.members.iter().position(|member| member.part == part) else { return 0 };
            let own = self.pads(pull.members[own], part, place);
            let others = pull.members.iter().map(|member| member.part == part).chain(std::iter::repeat(false));
            let others = pads.zip(others).filter(|(_, is_own)| !is_own);
            return others.map(|(other, _)| between(own, other)).min().unwrap_or(0);
        }
        let (Some(mut last), mut waiting) = (pads.next(), [None; MOST_JOINED]) else { return 0 };
        for (slot, pads) in waiting.iter_mut().zip(pads) {
            *slot = Some((i64::MAX, pads));
        }
        let mut length = 0;
        loop {
            let mut nearest: Option<(i64, usize)> = None;
            for (index, slot) in waiting.iter_mut().enumerate() {
                let Some((away, pads)) = slot else { continue };
                *away = (*away).min(between(last, *pads));
                nearest = Some(nearest.map_or((*away, index), |nearest| nearest.min((*away, index))));
            }
            let Some((away, pads)) = nearest.and_then(|(_, index)| waiting[index].take()) else { return length };
            length += away;
            last = pads;
        }
    }
}

/// As many components as a net has that is not large.
const MOST_JOINED: usize = 8;

/// The way along x and y between the nearest pads of two components.
fn between((at, pads): (Point, &[Point]), (other_at, others): (Point, &[Point])) -> i64 {
    let shift = at - other_at;
    let way = |a: Point, b: Point| (a.x + shift.x - b.x).abs() + (a.y + shift.y - b.y).abs();
    pads.iter().flat_map(|a| others.iter().map(move |b| way(*a, *b))).min().unwrap_or(0)
}

pub fn shifted(bounds: Bounds, by: Point) -> Bounds {
    Bounds { min: bounds.min + by, max: bounds.max + by }
}

/// Every pair of rooms that lie on the same side of the board.
pub fn on_both_sides<'a>(
    own: &'a [Vec<Bounds>; 2],
    other: &'a [Vec<Bounds>; 2],
) -> impl Iterator<Item = (Bounds, Bounds)> + 'a {
    let sides = own.iter().zip(other);
    sides.flat_map(|(own, other)| own.iter().flat_map(move |own| other.iter().map(move |other| (*own, *other))))
}
