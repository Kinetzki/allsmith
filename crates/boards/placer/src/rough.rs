//! Lets the parts swim until their connections are short and little overlaps, as metal finds its shape while it cools
//! down: at first nearly every move is allowed, at the end only those that improve something.

use allsmith_electronics_model::{Bounds, Point};

use crate::{
    dice::Dice,
    layout::{Layout, Place, on_both_sides, shifted},
    map::Map,
    pulls::Pull,
    seats::Seat,
    strips::surface,
};

/// Every part is moved about this often.
const ROUNDS: usize = 1_500;
/// So many pairs of parts are looked at, which keeps the time in bounds for boards with thousands of components.
const MOST_PAIRS: usize = 1_000_000_000;
/// In millimetres of connection.
const LAST_HEAT: f64 = 0.05;
/// What a square millimetre of overlap costs in millimetres of connection, at first and at last.
const LOAD: [f64; 2] = [0.3, 20.0];
/// Moves get shorter down to this.
const LAST_REACH: f64 = 1_500_000.0;
/// How near a part is put to one that it is connected to.
const BESIDE: i64 = 3_000_000;

pub fn rough(layout: &mut Layout) {
    let moving: Vec<usize> = (0..layout.parts.len()).filter(|part| !layout.is_settled[*part]).collect();
    if moving.is_empty() {
        return;
    }
    let map = Map::new(&layout.ground);
    let areas = (0..layout.parts.len()).map(|part| layout.area(part, layout.places[part])).collect();
    let mut swimming = Swimming { layout, areas, map, moving, dice: Dice::new(), heat: 0.0, load: 0.0, reach: 0 };
    swimming.scatter();
    let bounds = swimming.layout.ground.bounds;
    let size = bounds.width().max(bounds.height()) as f64;
    let count = swimming.moving.len();
    let rounds = ROUNDS.min(MOST_PAIRS / (2 * count * swimming.layout.parts.len())).max(1);
    for round in 0..rounds {
        let done = round as f64 / rounds as f64;
        let (left, done) = ((1.0 - done) * (1.0 - done) * (1.0 - done), done * done * done);
        swimming.heat = LAST_HEAT + size / 8e6 * left;
        swimming.load = LOAD[0] + LOAD[1] * done;
        swimming.reach = (LAST_REACH + size * left) as i64;
        for _ in 0..count {
            swimming.step();
        }
    }
}

struct Swimming<'a> {
    layout: &'a mut Layout,
    /// What each part takes up as a whole, where it stands now.
    areas: Vec<Bounds>,
    map: Map,
    moving: Vec<usize>,
    dice: Dice,
    heat: f64,
    load: f64,
    reach: i64,
}

impl Swimming<'_> {
    fn put(&mut self, part: usize, place: Place) {
        self.layout.places[part] = place;
        self.areas[part] = self.layout.area(part, place);
    }

    fn scatter(&mut self) {
        for part in self.moving.clone() {
            let bounds = self.layout.ground.bounds;
            let at =
                Point::nm(self.dice.between(bounds.min.x, bounds.max.x), self.dice.between(bounds.min.y, bounds.max.y));
            let place = self.any_seat(part).unwrap_or(Place { at, turn: 0 });
            self.put(part, place);
        }
    }

    fn step(&mut self) {
        let part = self.moving[self.dice.below(self.moving.len())];
        let now = self.layout.places[part];
        let kind = self.dice.below(100);
        let next = if !self.layout.parts[part].seats.is_empty() {
            if kind < 50 { self.along_the_edge(part) } else { self.any_seat(part) }
        } else {
            match kind {
                0..45 => {
                    let [x, y] = [0; 2].map(|_| self.dice.between(-self.reach, self.reach));
                    Some(Place { at: now.at + Point::nm(x, y), ..now })
                }
                45..65 => self.beside_a_partner(part),
                65..85 => {
                    let turn = (now.turn + 1 + self.dice.below(3)) % 4;
                    Some(Place {
                        at: self.middle(part, now) - self.middle(part, Place { at: Point::ORIGIN, turn }),
                        turn,
                    })
                }
                _ => {
                    self.swap(part);
                    None
                }
            }
        };
        let Some(next) = next.map(|next| self.on_the_board(part, next)) else { return };
        let change = self.cost(part, next) - self.cost(part, now);
        if self.accepts(change) {
            self.put(part, next);
        }
    }

    fn any_seat(&mut self, part: usize) -> Option<Place> {
        let seats = &self.layout.parts[part].seats;
        let seat = seats.get(self.dice.below(seats.len()))?;
        Some(Place { at: seat.point(self.dice.between(seat.from, seat.to)), turn: seat.turn })
    }

    fn along_the_edge(&mut self, part: usize) -> Option<Place> {
        let now = self.layout.places[part];
        let is_here = |seat: &&Seat| seat.turn == now.turn && seat.point(seat.along(now.at)) == now.at;
        let seat = self.layout.parts[part].seats.iter().find(is_here)?;
        let along = seat.along(now.at) + self.dice.between(-self.reach, self.reach);
        Some(Place { at: seat.point(along.clamp(seat.from, seat.to)), ..now })
    }

    fn beside_a_partner(&mut self, part: usize) -> Option<Place> {
        let layout = &*self.layout;
        let now = layout.places[part];
        let pull = &layout.pulls[*layout.pulls_of[part].get(self.dice.below(layout.pulls_of[part].len()))?];
        let own = pull.members.iter().find(|member| member.part == part)?;
        let own = layout.parts[part].poses[now.turn].spots[own.net][0];
        let chosen = self.dice.below(pull.members.len() + pull.fixed.len());
        let target = match pull.members.get(chosen) {
            Some(member) if member.part == part => return None,
            Some(member) => {
                let pads = &layout.pose(member.part).spots[member.net];
                layout.places[member.part].at + pads[member.only.unwrap_or_else(|| self.dice.below(pads.len()))]
            }
            None => {
                let pads = &pull.fixed[chosen - pull.members.len()];
                pads[self.dice.below(pads.len())]
            }
        };
        let near = Point::nm(self.dice.between(-BESIDE, BESIDE), self.dice.between(-BESIDE, BESIDE));
        Some(Place { at: target - own + near, ..now })
    }

    /// Two parts change places, middle to middle.
    fn swap(&mut self, part: usize) {
        let other = self.moving[self.dice.below(self.moving.len())];
        if other == part || !self.layout.parts[other].seats.is_empty() {
            return;
        }
        let before = self.cost(part, self.layout.places[part]) + self.cost(other, self.layout.places[other]);
        let [a, b] = [self.layout.places[part], self.layout.places[other]];
        let apart = self.middle(other, b) - self.middle(part, a);
        self.put(part, Place { at: a.at + apart, ..a });
        self.put(other, Place { at: b.at - apart, ..b });
        let after = self.cost(part, self.layout.places[part]) + self.cost(other, self.layout.places[other]);
        if !self.accepts(after - before) {
            self.put(part, a);
            self.put(other, b);
        }
    }

    fn middle(&self, part: usize, place: Place) -> Point {
        self.layout.parts[part].poses[place.turn].bounds.center() + place.at
    }

    /// With its middle, unless it stands at the edge.
    fn on_the_board(&self, part: usize, place: Place) -> Place {
        if !self.layout.parts[part].seats.is_empty() {
            return place;
        }
        let (middle, bounds) = (self.middle(part, place), self.layout.ground.bounds);
        let inside = Point::nm(middle.x.clamp(bounds.min.x, bounds.max.x), middle.y.clamp(bounds.min.y, bounds.max.y));
        Place { at: place.at + inside - middle, ..place }
    }

    /// In millimetres of connection.
    fn cost(&self, part: usize, place: Place) -> f64 {
        let layout = &*self.layout;
        let pulls = layout.pulls_of[part].iter().map(|pull| &layout.pulls[*pull]);
        let wires: f64 = pulls.map(|pull| pull.weight * self.span(pull, part, place) as f64).sum();
        let own = &layout.parts[part];
        let area = layout.area(part, place);
        let mut overlap = 0.0;
        let overlapping =
            self.areas.iter().enumerate().filter(|(other, theirs)| area.overlaps(theirs) && *other != part);
        for (other, _) in overlapping {
            let (theirs, contents) = (layout.places[other], &layout.parts[other]);
            for (a, b) in on_both_sides(&own.poses[place.turn].rooms, &contents.poses[theirs.turn].rooms) {
                let (a, b) = (shifted(a.grown(own.air), place.at), shifted(b.grown(contents.air), theirs.at));
                let width = a.max.x.min(b.max.x) - a.min.x.max(b.min.x);
                let height = a.max.y.min(b.max.y) - a.min.y.max(b.min.y);
                if width > 0 && height > 0 {
                    // The second term pushes them apart when one lies within the other.
                    let [width, height] = [width, height].map(|side| side as f64 / 1e6);
                    overlap += width * height + width.min(height);
                }
            }
        }
        if own.seats.is_empty() {
            for (side, rooms) in own.poses[place.turn].rooms.iter().enumerate() {
                for room in rooms {
                    let room = shifted(room.grown(own.air), place.at);
                    overlap += 2.0 * self.map.taken(side, room).min(surface(room));
                }
            }
        }
        wires / 1e6 + self.load * overlap
    }

    fn span(&self, pull: &Pull, part: usize, place: Place) -> i64 {
        let mut span = pull.span();
        for member in &pull.members {
            let place = if member.part == part { place } else { self.layout.places[member.part] };
            let pose = &self.layout.parts[member.part].poses[place.turn];
            let pads = match member.only {
                Some(only) => Bounds { min: pose.spots[member.net][only], max: pose.spots[member.net][only] },
                None => pose.reach[member.net],
            };
            span.touch(shifted(pads, place.at));
        }
        span.length()
    }

    /// Usually this is a power of e, which computers may round differently. The first terms of its series do as well.
    fn accepts(&mut self, change: f64) -> bool {
        if change <= 0.0 {
            return true;
        }
        let ratio = change / self.heat;
        let series = 1.0 + ratio * (1.0 + ratio / 2.0 * (1.0 + ratio / 3.0 * (1.0 + ratio / 4.0)));
        self.dice.share() * series < 1.0
    }
}
