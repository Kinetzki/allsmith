//! Gives the parts exact places near those that they have reached by swimming.

use std::collections::BTreeSet;

use allsmith_electronics_model::{Bounds, Point};

use crate::{
    GRID,
    free::{Taken, away, free_places, on_grid},
    ground::index,
    improve::Neighbour,
    layout::{Layout, Place, on_both_sides, shifted},
    strips::Strip,
};

/// What it costs to turn a part that has found its angle by swimming, in nanometres of connection. Every nanometre
/// away from its place costs one more.
const TURNING: f64 = 500_000.0;

/// Whether a part stays near where it is, or goes wherever its connections pull it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Stay,
    Shorten,
}

impl Layout {
    /// One after the other. Returns those that find no room.
    pub fn settle(&mut self, order: &[usize]) -> Vec<usize> {
        let mut without_room = Vec::new();
        let mut hopeless = BTreeSet::new();
        for &part in order {
            let kind = self.parts[part].kind;
            // Where one has found no room there is none for another one like it, unless their nets make a difference.
            let is_hopeless = hopeless.contains(&kind) && self.ground.copper.is_empty();
            if let Some((_, place)) = (!is_hopeless).then(|| self.best_place(part, Aim::Stay)).flatten() {
                self.places[part] = place;
                self.is_settled[part] = true;
            } else {
                hopeless.insert(kind);
                without_room.push(part);
            }
        }
        without_room
    }

    /// The free place that costs least, and its cost.
    pub fn best_place(&self, part: usize, aim: Aim) -> Option<(f64, Place)> {
        let seated = self.cheapest(part, aim, self.free_seats(part));
        seated.or_else(|| {
            let places = (0..4).flat_map(|turn| self.free_places(part, turn, aim));
            self.cheapest(part, aim, places.collect())
        })
    }

    fn cheapest(&self, part: usize, aim: Aim, places: Vec<Place>) -> Option<(f64, Place)> {
        let now = self.places[part];
        let window = places.iter().map(|place| self.area(part, *place)).reduce(Bounds::and)?;
        let neighbours = self.neighbours(part, window);
        let costs = places.into_iter().map(|place| (self.cost(part, place, &neighbours) + aim.cost(now, place), place));
        costs.min_by(|(one, a), (two, b)| one.total_cmp(two).then(a.cmp(b)))
    }

    /// In nanometres of connection. What lies neatly costs less.
    pub fn cost(&self, part: usize, place: Place, neighbours: &[Neighbour]) -> f64 {
        self.wires(part, place) - self.tidiness(part, place, neighbours)
    }

    fn free_places(&self, part: usize, turn: usize, aim: Aim) -> Vec<Place> {
        let own = &self.parts[part];
        let pose = &own.poses[turn];
        let taken = |window| self.taken(part, turn, &pose.rooms[index(own.placed.side)], window);
        let now = self.places[part];
        let on_the_spot = own.poses[now.turn].bounds.center() + now.at - pose.bounds.center();
        let wish = if aim == Aim::Stay { on_the_spot } else { self.wish(part, turn) };
        let bounds = pose.bounds.grown(own.air);
        let mut found = free_places(taken, self.ground.bounds, wish, Point::nm(bounds.width(), bounds.height()));
        let on_the_spot = on_grid(on_the_spot);
        if aim == Aim::Shorten && !taken(only(on_the_spot)).iter().any(|taken| taken.holds(on_the_spot)) {
            found.push(on_the_spot);
        }
        found.into_iter().map(|at| Place { at, turn }).collect()
    }

    /// At the edge of the board: next to others that stand there, where the part is now, and where it is pulled.
    fn free_seats(&self, part: usize) -> Vec<Place> {
        let mut places = Vec::new();
        for seat in &self.parts[part].seats {
            let rooms = &self.parts[part].poses[seat.turn].rooms[index(self.parts[part].placed.side)];
            let inside: Vec<Bounds> = rooms.iter().filter_map(|room| seat.inside(*room)).collect();
            let window = Bounds { min: seat.point(seat.from), max: seat.point(seat.to) };
            let taken = self.taken(part, seat.turn, &inside, window);
            let crossing = taken
                .iter()
                .map(|taken| taken.area)
                .filter(|area| seat.across(area.min) < seat.level && seat.level < seat.across(area.max));
            let row: Vec<[i64; 2]> = crossing.map(|area| [seat.along(area.min), seat.along(area.max)]).collect();
            let wishes = [self.places[part].at, self.wish(part, seat.turn)].map(|wish| seat.along(on_grid(wish)));
            let stops = wishes.into_iter().chain(row.iter().flatten().copied()).chain([seat.from, seat.to]);
            let mut stops: Vec<i64> = stops.map(|stop| stop.clamp(seat.from, seat.to)).collect();
            stops.sort_unstable();
            stops.dedup();
            stops.retain(|stop| !row.iter().any(|[low, high]| low < stop && stop < high));
            places.extend(stops.into_iter().map(|along| Place { at: seat.point(along), turn: seat.turn }));
        }
        places
    }

    /// What keeps the origin of the part from places in this window. `inside` has to lie on the board, besides its pads.
    fn taken(&self, part: usize, turn: usize, inside: &[Bounds], window: Bounds) -> Vec<Taken> {
        let own = &self.parts[part];
        let pose = &own.poses[turn];
        let within = self.reach(part, turn, window);
        let grown = pose.rooms.each_ref().map(|rooms| rooms.iter().map(|room| room.grown(own.air)).collect::<Vec<_>>());
        let mut taken = Vec::new();
        for (other, contents) in self.parts.iter().enumerate() {
            let place = self.places[other];
            if other == part || !self.is_settled[other] || !within.overlaps(&self.area(other, place)) {
                continue;
            }
            let is_neighbour = contents.placed.side == own.placed.side;
            for (a, b) in on_both_sides(&grown, &contents.poses[place.turn].rooms) {
                taken.push(Taken::new(a, shifted(b.grown(contents.air), place.at), is_neighbour));
            }
        }
        let rooms = on_both_sides(&grown, &self.ground.rooms).filter(|(_, room)| within.overlaps(room));
        taken.extend(rooms.map(|(a, b)| Taken::new(a, b, false)));
        let pads = pose.pads.map(|pads| pads.grown(self.ground.edge_gap));
        for wall in self.ground.walls.iter().filter(|wall| within.overlaps(wall)) {
            taken.extend(inside.iter().chain(&pads).map(|room| Taken::new(*room, *wall, false)));
        }
        taken.extend(self.foreign_copper(part, turn, within));
        taken
    }

    /// Everything that can be in the way of the part while its origin lies in this window.
    fn reach(&self, part: usize, turn: usize, window: Bounds) -> Bounds {
        let own = &self.parts[part];
        let bounds = own.poses[turn].bounds.grown(own.air.max(self.ground.edge_gap) + GRID);
        Bounds { min: window.min + bounds.min, max: window.max + bounds.max }
    }

    /// Where pads would come too near to tracks and vias of other nets that lie there.
    fn foreign_copper(&self, part: usize, turn: usize, within: Bounds) -> impl Iterator<Item = Taken> {
        let own = &self.parts[part];
        let near = self.ground.copper.iter().filter(move |copper| within.overlaps(&copper.area));
        near.flat_map(move |copper| {
            let is_foreign = move |strip: &&Strip| copper.net.is_none() || copper.net != strip.net;
            let strips = own.poses[turn].strips.iter().filter(is_foreign);
            let met = strips.filter(move |strip| strip.meets(own.placed.side, copper.is_on));
            met.map(move |strip| Taken::new(strip.area, copper.area, false))
        })
    }

    /// Whether the part can take over the place of another one that is just like it.
    pub fn is_clear_of_copper(&self, part: usize, place: Place) -> bool {
        let within = self.reach(part, place.turn, only(place.at));
        !self.foreign_copper(part, place.turn, within).any(|taken| taken.holds(place.at))
    }
}

fn only(point: Point) -> Bounds {
    Bounds { min: point, max: point }
}

impl Aim {
    fn cost(self, now: Place, place: Place) -> f64 {
        match self {
            Self::Shorten => 0.0,
            Self::Stay => away(place.at, now.at) as f64 + if place.turn == now.turn { 0.0 } else { TURNING },
        }
    }
}
