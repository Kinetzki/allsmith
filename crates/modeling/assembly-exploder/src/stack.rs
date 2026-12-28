//! Parts that lie on each other along an axis, and how far each one goes along it.

use std::collections::BTreeMap;

use glam::DVec3;

use crate::{
    Assembly,
    circles::without_circles,
    heights::heights,
    levels::levels,
    order::Order,
    relation::{Relation, lie_in_each_other},
    seen::View,
    sideways::{Exit, Exits},
};

/// Parts that share less than this of the narrower one's width stand beside each other, even if they touch.
const BESIDE: f64 = 0.1;

pub struct Stack {
    /// The number of the axis, or `None` for the one along which most parts leave.
    pub axis: Option<usize>,
    pub direction: DVec3,
    /// For each part the one that stands for all that go along this axis as one. What does not leave along it goes along
    /// with the part it is joined to.
    pub nodes: Vec<usize>,
    pub orders: Vec<Order>,
    /// How far each part goes.
    pub heights: Vec<f64>,
    pub turned: usize,
}

impl Stack {
    fn new(
        assembly: &Assembly<'_>,
        axis: Option<usize>,
        direction: DVec3,
        nodes: Vec<usize>,
        orders: &[Order],
    ) -> Self {
        let Assembly { parts, tree, stays, .. } = assembly;
        let (orders, turned) = without_circles(orders.to_vec(), parts.len());
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (part, group) in connected(&nodes, orders.iter()).into_iter().enumerate() {
            groups.entry(group).or_default().push(part);
        }
        let bases = groups.into_values().filter_map(|group| assembly.base(&group)).map(|base| nodes[base]);
        let bases: Vec<usize> = bases.collect();
        let of_nodes = heights(parts.len(), nodes[*stays], &bases, &orders, &tree.outwards(&nodes));
        let heights = nodes.iter().map(|node| of_nodes[*node]).collect();
        Self { axis, direction, nodes, orders, heights, turned }
    }

    /// Along the axis along which most parts leave. Equal parts at the same height go as one (A465).
    pub fn main(assembly: &Assembly<'_>, exits: &Exits) -> Self {
        let Assembly { parts, main, tree, scale, .. } = assembly;
        let goes_up = |part: &usize| exits.of_parts[*part].is_none();
        let going_up: Vec<usize> = (0..parts.len()).filter(goes_up).collect();
        let levels = levels(parts, &going_up, *scale);
        let node = |part: usize| levels[tree.inwards(part).find(goes_up).unwrap_or(part)];
        let nodes: Vec<usize> = (0..parts.len()).map(node).collect();
        let carriers: Vec<Option<usize>> = (0..parts.len()).map(|part| exits.carrier(part, tree)).collect();

        let pairs = going_up.iter().enumerate().flat_map(|(at, a)| going_up[at + 1..].iter().map(move |b| (*a, *b)));
        let on_carriers = going_up.iter().filter_map(|part| Some((carriers[*part]?, *part)));
        let order = |(a, b): (usize, usize), are_joined: bool| {
            Order::between((nodes[a], &parts[a].seen), (nodes[b], &parts[b].seen), are_joined, *scale)
        };
        let (mut orders, mut others) = (Vec::new(), Vec::new());
        for (a, b) in pairs.chain(on_carriers).filter(|(a, b)| nodes[*a] != nodes[*b]) {
            match order((a, b), assembly.are_joined(a, b)) {
                Some(order) => orders.push(order),
                // What goes along with the same part keeps its place across, so it can still get in the way.
                None if carriers[a] == carriers[b] || carriers[b] == Some(a) => others.push((a, b)),
                None => {}
            }
        }
        loop {
            let stack = Self::new(assembly, None, main.direction(), nodes.clone(), &orders);
            let run_into_each_other = |(a, b): &(usize, usize)| {
                let (one, other) = (&parts[*a].seen, &parts[*b].seen);
                let way = DVec3::Z * (stack.heights[*b] - stack.heights[*a]);
                let shared = one.bounds.shared(&other.bounds.moved(way));
                let narrow = one.bounds.size().min(other.bounds.size()).truncate().min_element();
                shared.z > scale.finest()
                    && shared.truncate().min_element() > BESIDE * narrow
                    && lie_in_each_other(one, other, way, *scale)
            };
            let (caught, free): (Vec<_>, Vec<_>) = others.into_iter().partition(run_into_each_other);
            if caught.is_empty() {
                return stack;
            }
            orders.extend(caught.into_iter().filter_map(|pair| order(pair, true)));
            others = free;
        }
    }

    /// Along the axis of one or more exits. Those that leave there are compared with each other, and with what stays
    /// beside them. All that does not leave there keeps its place.
    pub fn sideways(assembly: &Assembly<'_>, exits: &Exits, main: &Self, axis: usize, view: &View<'_>) -> Self {
        let Assembly { parts, tree, stays, scale, .. } = assembly;
        let leaves = |part: &usize| exits.axis(*part) == Some(axis);
        let leaving: Vec<usize> = (0..parts.len()).filter(leaves).collect();
        let node = |part: usize| tree.inwards(part).find(leaves).unwrap_or(*stays);
        let nodes: Vec<usize> = (0..parts.len()).map(node).collect();

        let mut orders = Vec::new();
        for part in &leaving {
            let (Some(exit), Some(holder), Some(is_up)) =
                (exits.of_parts[*part], tree.holders[*part], exits.is_up(*part, tree))
            else {
                continue;
            };
            let Exit { is_up: is_above, way, .. } = exit;
            orders.push(Order::known(nodes[holder.part], *part, is_above, way));
            let stays_beside = |other: &usize| {
                let room = parts[*other].seen.bounds.shared(&parts[*part].seen.bounds);
                *other != holder.part
                    && exits.of_parts[*other].is_none()
                    && exits.carrier(*other, tree) == exits.carrier(*part, tree)
                    && (main.heights[*other] - main.heights[*part]).abs() <= scale.level()
                    && room.min_element() >= -scale.level()
            };
            for other in (0..parts.len()).filter(stays_beside) {
                let relation = || Relation::between(view.part(*part)?, view.part(other)?, *scale);
                if let Some(until_clear) = relation().and_then(|relation| relation.until_clear(is_up)) {
                    orders.push(Order::known(nodes[other], *part, is_up, until_clear + scale.gap()));
                }
            }
        }
        for (at, a) in leaving.iter().enumerate() {
            for b in leaving[at + 1..].iter().filter(|b| !tree.is_held_by(*a, **b) && !tree.is_held_by(**b, *a)) {
                let (Some(one), Some(other)) = (view.part(*a), view.part(*b)) else { continue };
                orders.extend(Order::between((*a, one), (*b, other), assembly.are_joined(*a, *b), *scale));
            }
        }
        Self::new(assembly, Some(axis), view.frame.direction(), nodes, &orders)
    }
}

/// For each part a number that all those have in common that orders connect with each other.
pub fn connected<'a>(nodes: &[usize], orders: impl Iterator<Item = &'a Order>) -> Vec<usize> {
    let mut numbers = nodes.to_vec();
    for order in orders {
        let (one, other) = (numbers[order.low], numbers[order.high]);
        if one != other {
            numbers.iter_mut().filter(|number| **number == other).for_each(|number| *number = one);
        }
    }
    numbers
}
