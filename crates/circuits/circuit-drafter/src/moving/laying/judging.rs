//! Looks for the way that a wire takes to where something has moved.

use std::collections::HashSet;

use allsmith_electronics_model::Point;

use super::{Laying, length, toward};
use crate::{
    moving::ways,
    touch::{Line, What},
};

/// That a chain of wires may consist of, unless it had more already.
const MOST_PIECES: usize = 4;

/// From the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Quality {
    Clear,
    /// It meets something of its own net on the way.
    Meeting,
    /// It has many corners, or runs into a symbol to reach a pin from inside.
    Awkward,
}

impl Laying<'_> {
    /// Whether something has come to lie on what stays, and that leads to `start` already.
    pub(super) fn is_led(&mut self, start: Point, to: Point, net: usize) -> bool {
        let (Some(goals), Some(here)) = (self.at(start, net), self.at(to, net)) else { return false };
        if !self.is_joined(&goals, start) {
            return false;
        }
        let stays = |index: &usize| !self.put_down.contains(&self.field.thing(*index).what);
        let mut open: Vec<usize> = here.into_iter().filter(stays).collect();
        let mut seen: HashSet<usize> = open.iter().copied().collect();
        while let Some(index) = open.pop() {
            if goals.contains(&index) {
                return true;
            }
            let touching = self.field.touching(&self.field.thing(index).line);
            open.extend(touching.into_iter().filter(|other| !self.is_loose(*other) && seen.insert(*other)));
        }
        false
    }

    pub(super) fn best_way(&mut self, chain: &[Point], to: Point, net: usize) -> Option<Vec<Point>> {
        let most = MOST_PIECES.max(chain.len() - 1);
        let bent: Vec<_> = ways::bent(chain, to).filter_map(|way| self.judged(way, chain, net, most)).collect();
        // A wire without corners leads in two ways. One can be shorter because its beginning is there already.
        let corners = |way: &Vec<Point>| if chain.len() > 2 { 0 } else { way.len() };
        let best = bent.into_iter().min_by_key(|(quality, way)| (*quality, corners(way)));
        let mut best = match best {
            Some((Quality::Clear, way)) => return Some(way),
            best => best,
        };
        for (quality, way) in ways::stepped(chain, to).filter_map(|way| self.judged(way, chain, net, most)) {
            if quality == Quality::Clear {
                return Some(way);
            }
            if best.as_ref().is_none_or(|(best, _)| quality < *best) {
                best = Some((quality, way));
            }
        }
        best.map(|(_, way)| way)
    }

    /// The way without what is there already. None if it would touch another net.
    fn judged(&mut self, way: Vec<Point>, chain: &[Point], net: usize, most: usize) -> Option<(Quality, Vec<Point>)> {
        let mut way = ways::tidy(way);
        for _ in 0..2 {
            self.shorten(&mut way, net);
            way.reverse();
        }
        let (start, end) = (*way.first()?, *way.last()?);
        if way.len() == 1 {
            let here = self.at(start, net)?;
            return self.is_joined(&here, start).then_some((Quality::Clear, way));
        }
        let mut quality = Quality::Clear;
        for ends in way.windows(2) {
            let piece = Line { from: ends[0], to: ends[1] };
            for other in self.meeting(&piece, net)? {
                if piece.contacts(&other).any(|point| point != start && point != end) {
                    quality = Quality::Meeting;
                }
            }
        }
        let is_as_before = chain.get(1).is_some_and(|next| toward(start, *next) == toward(start, way[1]));
        let runs_inside = !is_as_before && self.is_inside(start, way[1]) || self.is_inside(end, way[way.len() - 2]);
        if way.len() - 1 > most || runs_inside {
            quality = Quality::Awkward;
        }
        Some((quality, way))
    }

    /// Lets a way begin where the wires end that lead from its first point towards its second.
    fn shorten(&mut self, way: &mut Vec<Point>, net: usize) {
        while let [start, next, ..] = way[..] {
            let Some(here) = self.at(start, net).filter(|here| self.is_joined(here, start)) else { return };
            let piece = Line { from: start, to: next };
            let here = here.iter().map(|index| self.field.thing(*index));
            let wires = here.filter(|thing| matches!(thing.what, What::Wire(_)));
            let shared = wires.flat_map(|wire| wire.line.contacts(&piece));
            match shared.max_by_key(|point| length(start, *point)) {
                Some(reached) if reached == next => {
                    way.remove(0);
                }
                Some(reached) if reached != start => way[0] = reached,
                _ => return,
            }
        }
    }

    /// What touches a line. None if something belongs to another net.
    fn meeting(&mut self, line: &Line, net: usize) -> Option<Vec<Line>> {
        let mut lines = Vec::new();
        for index in self.field.touching(line) {
            if self.drawn.net_of(self.field, index) != Some(net) {
                return None;
            }
            lines.push(self.field.thing(index).line);
        }
        Some(lines)
    }

    /// What touches a point and will stay there. None if something belongs to another net.
    pub(super) fn at(&mut self, point: Point, net: usize) -> Option<Vec<usize>> {
        let here = self.field.touching(&Line::at(point));
        if here.iter().any(|index| self.drawn.net_of(self.field, *index) != Some(net)) {
            return None;
        }
        Some(here.into_iter().filter(|index| !self.is_loose(*index)).collect())
    }

    /// Whether things that touch a point are connected with each other there.
    pub(super) fn is_joined(&self, here: &[usize], point: Point) -> bool {
        here.len() < 2 || self.has_end_at(here, point)
    }

    /// Whether a wire from the end of a pin to the next point runs into its symbol.
    fn is_inside(&self, end: Point, next: Point) -> bool {
        let here = self.field.touching(&Line::at(end)).into_iter().map(|index| self.field.thing(index));
        let mut pins = here.filter(|thing| thing.line.from == end);
        pins.any(|pin| pin.inward.is_some_and(|inward| toward(end, next) == (inward.x, inward.y)))
    }
}
