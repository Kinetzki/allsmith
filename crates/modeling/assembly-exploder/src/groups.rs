//! The last check: at the end, no part lies in another one.

use std::collections::BTreeMap;

use glam::DVec3;

use crate::{
    Assembly,
    relation::lie_in_each_other,
    seen::{LastViews, View},
    sideways::Exits,
    space::Bounds,
    stack::{Stack, connected},
};

/// Parts that go on together: those that lie on each other, or a single one.
struct Group {
    parts: Vec<usize>,
    axis: Option<usize>,
    direction: DVec3,
    /// What leaves sideways only goes on outwards. For all others the first part in the way decides.
    side: Option<f64>,
}

/// Groups that have nothing to do with each other can still meet. Each one goes along with what it is joined to, and then
/// on until it lies in none of those before it.
pub struct LastCheck<'a> {
    assembly: &'a Assembly<'a>,
    exits: &'a Exits,
    /// Where each part goes before the check.
    ways: Vec<DVec3>,
}

impl<'a> LastCheck<'a> {
    pub fn new(assembly: &'a Assembly<'a>, exits: &'a Exits, stacks: &[Stack]) -> Self {
        let way = |part: usize| stacks.iter().map(|stack| stack.direction * stack.heights[part]).sum();
        Self { assembly, exits, ways: (0..assembly.parts.len()).map(way).collect() }
    }

    /// Where each part goes after the check.
    pub fn ways(&self, stacks: &[Stack], views: &mut LastViews<'_>) -> Vec<DVec3> {
        let mut groups: Vec<Group> = stacks.iter().flat_map(|stack| self.groups(stack)).collect();
        // The part that stays comes first, and then those with fewer joints before them, so that what a group is joined to
        // has its place by then.
        let depth = |group: &Group| self.assembly.tree.depths[self.lead(group)];
        groups.sort_by_key(|group| (!group.parts.contains(&self.assembly.stays), depth(group)));
        let mut further = vec![DVec3::ZERO; self.ways.len()];
        let mut placed: Vec<(usize, DVec3)> = Vec::new();
        for group in &groups {
            let holder = self.assembly.tree.holders[self.lead(group)];
            let start = holder.map_or(DVec3::ZERO, |holder| further[holder.part]);
            let view = group.axis.map(|axis| views.along(self.exits.axes[axis]));
            let way = start + group.direction * self.further(group, start, &placed, view);
            for part in &group.parts {
                further[*part] = way;
                placed.push((*part, self.ways[*part] + way));
            }
        }
        self.ways.iter().zip(further).map(|(way, further)| *way + further).collect()
    }

    fn groups(&self, stack: &Stack) -> Vec<Group> {
        let Assembly { parts, tree, .. } = self.assembly;
        let leaves = |part: &usize| self.exits.axis(*part) == stack.axis;
        let side = |part: usize| self.exits.is_up(part, tree).map(|is_up| if is_up { 1.0 } else { -1.0 });
        let go_together = |low: usize, high: usize| leaves(&low) && leaves(&high) && side(low) == side(high);
        let numbers = connected(&stack.nodes, stack.orders.iter().filter(|order| go_together(order.low, order.high)));
        let mut groups: BTreeMap<(usize, Option<usize>), Vec<usize>> = BTreeMap::new();
        for part in (0..parts.len()).filter(leaves) {
            groups.entry((numbers[part], self.exits.carrier(part, tree))).or_default().push(part);
        }
        let group =
            |parts: Vec<usize>| Group { axis: stack.axis, direction: stack.direction, side: side(parts[0]), parts };
        groups.into_values().map(group).collect()
    }

    /// The part through which a group is joined to others.
    fn lead(&self, group: &Group) -> usize {
        let depth = |part: &usize| self.assembly.tree.depths[*part];
        group.parts.iter().copied().min_by_key(depth).unwrap_or_default()
    }

    /// How much further a group goes along its direction until none of its parts lies in one that has its place. The view
    /// is the one along this direction, unless that is the main one.
    fn further(&self, group: &Group, start: DVec3, placed: &[(usize, DVec3)], view: Option<&View<'_>>) -> f64 {
        let Assembly { parts, main, scale, .. } = self.assembly;
        let frame = view.map_or(main, |view| &view.frame);
        let look = |part: usize| match view {
            Some(view) => view.part(part),
            None => Some(&parts[part].seen),
        };
        let mut side = group.side;
        let mut further = 0.0;
        loop {
            let mut step: f64 = 0.0;
            for part in &group.parts {
                let way = self.ways[*part] + start + group.direction * further;
                let room = self.room(*part, way);
                for (other, others_way) in placed {
                    // Most are nowhere near, so there is no need to look at them along another direction.
                    if room.shared(&self.room(*other, *others_way)).min_element() <= scale.finest() {
                        continue;
                    }
                    let (Some(one), Some(other)) = (look(*part), look(*other)) else { continue };
                    let (way, others_way) = (frame.turned(way), frame.turned(*others_way));
                    if !lie_in_each_other(one, other, others_way - way, *scale) {
                        continue;
                    }
                    let (one, other) = (one.bounds.moved(way), other.bounds.moved(others_way));
                    let is_above = one.middle().z >= other.middle().z;
                    let until_clear = if *side.get_or_insert(if is_above { 1.0 } else { -1.0 }) > 0.0 {
                        other.high.z - one.low.z
                    } else {
                        one.high.z - other.low.z
                    };
                    step = step.max(until_clear + scale.gap());
                }
            }
            match side {
                Some(side) if step > 0.0 => further += side * step,
                _ => return further,
            }
        }
    }

    /// The box around a part that has gone its way, in the space in which most parts leave upwards.
    fn room(&self, part: usize, way: DVec3) -> Bounds {
        self.assembly.parts[part].seen.bounds.moved(self.assembly.main.turned(way))
    }
}
