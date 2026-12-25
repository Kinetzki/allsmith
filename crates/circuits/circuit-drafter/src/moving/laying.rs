//! Puts things down on a page and leads wires to them, without connecting any two nets.

mod joints;
mod judging;

use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
};

use allsmith_electronics_model::{Length, Point, WireId};

use super::{Blocked, Lift, chain::Chain, drawn::Drawn};
use crate::{
    field::Field,
    pins::WIRES,
    touch::{Line, Owner, Thing, What},
};

/// Something that has to stay connected.
pub struct Held {
    pub what: What,
    pub to: Point,
    pub net: usize,
    /// The wires that have to lead there now.
    pub chain: Chain,
}

pub struct Laying<'a> {
    field: &'a mut Field,
    drawn: Drawn,
    held: Vec<Held>,
    /// Wires that are still to be laid anew, each with those of `held` whose chain it belongs to.
    loose: BTreeMap<WireId, BTreeSet<usize>>,
    /// Those that were touched, as they were and as they are.
    wires: BTreeMap<WireId, (Option<Line>, Option<Line>)>,
    put_down: BTreeSet<What>,
}

impl<'a> Laying<'a> {
    /// `wires` are those that are to be put down, as they lay before.
    pub fn new(field: &'a mut Field, drawn: Drawn, held: Vec<Held>, wires: BTreeMap<WireId, Line>) -> Self {
        let wires = wires.into_iter().map(|(id, line)| (id, (Some(line), None))).collect();
        let mut laying = Self { field, drawn, held, loose: BTreeMap::new(), wires, put_down: BTreeSet::new() };
        for (index, held) in laying.held.iter().enumerate() {
            for id in held.chain.ids() {
                laying.loose.entry(id).or_default().insert(index);
            }
        }
        // The last piece of each chain is in the way. The others often stay, so that new ones had better avoid them.
        for index in 0..laying.held.len() {
            match laying.held[index].chain.wires.last().copied() {
                Some(last) => laying.set(last, None, laying.held[index].net),
                None => laying.release(index),
            }
        }
        laying
    }

    /// If the wire of a name at a pin gets another length, tells which.
    pub fn put(&mut self, lift: Lift) -> Result<Option<Length>, Blocked> {
        let Lift { thing, net, is_fixed } = lift;
        let Line { from: end, to } = thing.line;
        let what = thing.what;
        self.put_down.insert(what);
        let blocked = |(other, at)| Blocked::Touch { what, other, at };
        let outward = match thing.inward {
            Some(inward) if matches!(what, What::Pin { .. }) && end != to => -inward,
            _ => {
                self.make_way(&thing.line, net).map_err(blocked)?;
                match what {
                    What::Wire(id) => self.set(id, Some(thing.line), net),
                    _ => self.add(thing, net),
                }
                return Ok(None);
            }
        };
        self.make_way(&Line::at(end), net).map_err(blocked)?;
        let others = WIRES.iter().filter(|_| !is_fixed).map(|length| {
            let (x, y) = (outward.x * length.nm(), outward.y * length.nm());
            (Some(*length), Line { from: end, to: end + Point::nm(x, y) })
        });
        for (length, line) in iter::once((None, thing.line)).chain(others) {
            if self.make_way(&line, net).is_ok() {
                self.add(Thing { line, ..thing }, net);
                return Ok(length);
            }
        }
        Err(Blocked::Name(what))
    }

    pub fn lead_all(&mut self) -> Result<(), Blocked> {
        for index in 0..self.held.len() {
            self.lead(index)?;
        }
        for index in 0..self.held.len() {
            self.cut_back(index);
            self.unite(index);
        }
        Ok(())
    }

    /// The wires that are not as they were, the new ones last.
    pub fn finish(self) -> Vec<(WireId, Option<Line>)> {
        let (known, new): (Vec<_>, Vec<_>) = self.wires.into_iter().partition(|(_, (before, _))| before.is_some());
        let wires = known.into_iter().chain(new).filter_map(|(id, (before, now))| {
            let now = now.map(|line| facing(line, before));
            (now != before).then_some((id, now))
        });
        wires.collect()
    }

    fn lead(&mut self, index: usize) -> Result<(), Blocked> {
        self.release(index);
        let Held { what, to, net, chain } = &self.held[index];
        let (what, to, net, points) = (*what, *to, *net, chain.points.clone());
        if points.first().is_some_and(|start| self.is_led(*start, to, net) && self.join(*start, to, net)) {
            return Ok(());
        }
        let way = self.best_way(&points, to, net).ok_or(Blocked::Wire(what))?;
        self.lay(index, way);
        Ok(())
    }

    /// Lays wires along a way. Those of the chain are used again, beginning where nothing has moved.
    fn lay(&mut self, index: usize, mut way: Vec<Point>) {
        let Held { net, chain, .. } = &self.held[index];
        let (net, rest, first) = (*net, chain.rest, chain.points.first().copied());
        let ids: Vec<WireId> = chain.ids().filter(|id| self.line_of(*id).is_none()).collect();
        if let [start, next, ..] = way[..]
            && let Some((id, far)) = self.going_on(start, next)
            && (rest == Some(id) || first != Some(start))
        {
            self.set(id, Some(Line { from: far, to: next }), net);
            way.remove(0);
        }
        let ids = ids.into_iter().chain(iter::repeat_with(WireId::new));
        for (ends, id) in way.windows(2).zip(ids) {
            self.set(id, Some(Line { from: ends[0], to: ends[1] }), net);
        }
    }

    /// A wire that ends where another one begins, and can become longer instead, with its other end.
    fn going_on(&self, start: Point, next: Point) -> Option<(WireId, Point)> {
        let touching = self.field.touching(&Line::at(start));
        let mut wires = touching.iter().filter_map(|index| {
            let Thing { what: What::Wire(id), line, .. } = self.field.thing(*index) else { return None };
            let far = if line.to == start { line.from } else { line.to };
            let goes_on = (line.from == start || line.to == start) && toward(far, start) == toward(start, next);
            (goes_on && !self.is_loose(*index)).then_some((*index, *id, far))
        });
        let (index, id, far) = wires.next()?;
        // Its end may be all that connects two others that cross there.
        let others = touching.iter().copied().filter(|other| *other != index && !self.is_loose(*other));
        let others: Vec<usize> = others.collect();
        (others.is_empty() || self.has_end_at(&others, start)).then_some((id, far))
    }

    /// Takes a chain off the page.
    fn release(&mut self, index: usize) {
        let Held { net, chain, .. } = &self.held[index];
        let (net, wires, rest) = (*net, chain.wires.clone(), chain.rest);
        let (firm, next) = (chain.points.first().copied(), chain.points.get(1).copied());
        for wire in wires {
            if self.loose.remove(&wire).is_some() {
                self.set(wire, None, net);
            }
        }
        let Some((rest, (firm, next))) = rest.zip(firm.zip(next)) else { return };
        let Some(chains) = self.loose.get_mut(&rest) else { return };
        let is_uncut = chains.remove(&index);
        if chains.is_empty() {
            self.loose.remove(&rest);
        }
        if let Some(line) = self.line_of(rest).filter(|_| is_uncut) {
            let line = if line.from == next { Line { from: firm, ..line } } else { Line { to: firm, ..line } };
            self.set(rest, (line.from != line.to).then_some(line), net);
        }
    }

    /// Takes away what is in the way and will get another place anyway. Fails with something of another net that stays.
    fn make_way(&mut self, line: &Line, net: usize) -> Result<(), (What, Point)> {
        while let Some(index) = self.foreign(line, net) {
            let other = self.field.thing(index);
            let at = line.contacts(&other.line).next().unwrap_or(line.from);
            let what = other.what;
            let What::Wire(id) = what else { return Err((what, at)) };
            let Some(chains) = self.loose.get(&id).cloned() else { return Err((what, at)) };
            chains.into_iter().for_each(|chain| self.release(chain));
        }
        Ok(())
    }

    fn foreign(&mut self, line: &Line, net: usize) -> Option<usize> {
        let touching = self.field.touching(line);
        touching.into_iter().find(|index| self.drawn.net_of(self.field, *index) != Some(net))
    }

    fn has_end_at(&self, here: &[usize], point: Point) -> bool {
        let mut lines = here.iter().map(|index| self.field.thing(*index).line);
        lines.any(|line| line.from == point || line.to == point)
    }

    fn is_loose(&self, index: usize) -> bool {
        matches!(self.field.thing(index).what, What::Wire(id) if self.loose.contains_key(&id))
    }

    fn line_of(&self, wire: WireId) -> Option<Line> {
        self.field.of(Owner::Wire(wire)).first().map(|index| self.field.thing(*index).line)
    }

    fn set(&mut self, id: WireId, line: Option<Line>, net: usize) {
        let before = self.line_of(id);
        self.wires.entry(id).or_insert((before, None)).1 = line;
        self.field.take_all(Owner::Wire(id));
        if let Some(line) = line {
            self.add(Thing { what: What::Wire(id), line, name: None, inward: None }, net);
        }
    }

    fn add(&mut self, thing: Thing, net: usize) {
        let index = self.field.add(thing);
        self.drawn.add(index, net);
    }
}

/// Nobody sees which end of a wire comes first. It stays so that a wire that is as it was can be told.
fn facing(line: Line, before: Option<Line>) -> Line {
    let Some(before) = before else { return line };
    let far = |line: &Line| {
        let keeps_end = line.from == before.from || line.to == before.to;
        (!keeps_end, length(before.from, line.from) + length(before.to, line.to))
    };
    let turned = Line { from: line.to, to: line.from };
    if far(&turned) < far(&line) { turned } else { line }
}

fn toward(from: Point, to: Point) -> (i64, i64) {
    ((to.x - from.x).signum(), (to.y - from.y).signum())
}

/// Along the axes.
fn length(from: Point, to: Point) -> i64 {
    (to.x - from.x).abs() + (to.y - from.y).abs()
}
