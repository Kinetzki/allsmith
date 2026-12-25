//! What becomes of a point that something has left, and of one that it has come to.

use allsmith_electronics_model::{Point, WireId};

use super::{Held, Laying, length, toward};
use crate::touch::{Line, Owner, Thing, What};

impl Laying<'_> {
    /// Connects what lies on a point. Where lines merely cross, one of them is cut in two, if possible one that stays:
    /// its part towards `from` becomes a wire of its own.
    pub(super) fn join(&mut self, from: Point, at: Point, net: usize) -> bool {
        let Some(here) = self.at(at, net) else { return false };
        if self.is_joined(&here, at) {
            return true;
        }
        let here = here.iter().map(|index| self.field.thing(*index));
        let wires = here.filter_map(|thing| match thing.what {
            What::Wire(id) => Some((self.put_down.contains(&thing.what), id, thing.line)),
            _ => None,
        });
        let Some((_, id, line)) = wires.min_by_key(|(has_moved, ..)| *has_moved) else { return false };
        let is_facing = toward(at, line.from) == toward(at, from);
        let (near, far) = if is_facing { (line.from, line.to) } else { (line.to, line.from) };
        self.set(id, Some(Line { from: at, to: far }), net);
        self.set(WireId::new(), Some(Line { from: near, to: at }), net);
        true
    }

    /// Where a chain was held in the middle of a wire, and what held it has gone along this wire: nothing needs the end
    /// any more that has stayed.
    pub(super) fn cut_back(&mut self, index: usize) {
        let Held { net, chain, .. } = &self.held[index];
        let (net, Some(rest), Some(end)) = (*net, chain.rest, chain.points.first().copied()) else { return };
        let Some(line) = self.line_of(rest).filter(|line| line.from == end || line.to == end) else { return };
        let own = self.field.of(Owner::Wire(rest)).to_vec();
        let others = self.field.touching(&line).into_iter().filter(|other| !own.contains(other));
        let others: Vec<Line> = others.map(|other| self.field.thing(other).line).collect();
        if others.iter().any(|other| other.holds(end)) {
            return;
        }
        let far = if line.from == end { line.to } else { line.from };
        let nearest = others.iter().flat_map(|other| line.contacts(other)).min_by_key(|point| length(end, *point));
        if let Some(nearest) = nearest {
            self.set(rest, (nearest != far).then_some(Line { from: far, to: nearest }), net);
        }
    }

    /// Makes one wire of two that lie in line, if nothing else meets them any more where a chain was held.
    pub(super) fn unite(&mut self, index: usize) {
        let Held { net, chain, .. } = &self.held[index];
        let (net, Some(point)) = (*net, chain.points.first().copied()) else { return };
        let here = self.field.touching(&Line::at(point));
        let wires = here.iter().filter_map(|index| {
            let Thing { what: What::Wire(id), line, .. } = self.field.thing(*index) else { return None };
            Some((*id, line.is_straight().then(|| line.other_end(point))??))
        });
        let wires: Vec<(WireId, Point)> = wires.collect();
        if let [(id, start), (other, end)] = wires[..]
            && here.len() == 2
            && toward(start, point) == toward(point, end)
        {
            self.set(other, None, net);
            self.set(id, Some(Line { from: start, to: end }), net);
        }
    }
}
