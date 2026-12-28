//! What each part is joined to, seen from the part that stays.

use std::{collections::VecDeque, iter, mem};

use glam::DVec3;

pub struct Joint {
    pub parent: usize,
    pub child: usize,
    pub axis: Option<DVec3>,
}

/// The part that another one goes along with, and the axis of the joint between them.
#[derive(Clone, Copy)]
pub struct Holder {
    pub part: usize,
    pub axis: Option<DVec3>,
}

pub struct Tree {
    pub holders: Vec<Option<Holder>>,
    /// How many joints lie between a part and one without a holder.
    pub depths: Vec<usize>,
}

impl Tree {
    /// Nothing holds the part that stays. If it is the child of a joint, its parent goes along with it.
    pub fn new(count: usize, stays: usize, joints: &[Joint]) -> Self {
        let mut tree = Self { holders: vec![None; count], depths: vec![0; count] };
        let mut is_reached = vec![false; count];
        let is_child = |part: &usize| joints.iter().any(|joint| joint.child == *part);
        let (children, others): (Vec<usize>, Vec<usize>) = (0..count).partition(is_child);
        for root in iter::once(stays).chain(others).chain(children) {
            if mem::replace(&mut is_reached[root], true) {
                continue;
            }
            let mut open = VecDeque::from([root]);
            while let Some(part) = open.pop_front() {
                for joint in joints {
                    let next = match part {
                        _ if part == joint.parent => joint.child,
                        _ if part == joint.child => joint.parent,
                        _ => continue,
                    };
                    if !mem::replace(&mut is_reached[next], true) {
                        tree.holders[next] = Some(Holder { part, axis: joint.axis });
                        tree.depths[next] = tree.depths[part] + 1;
                        open.push_back(next);
                    }
                }
            }
        }
        tree
    }

    /// A part, what holds it, what holds that one, and so on.
    pub fn inwards(&self, part: usize) -> impl Iterator<Item = usize> {
        iter::successors(Some(part), |part| Some(self.holders[*part]?.part))
    }

    pub fn is_held_by(&self, part: usize, holder: usize) -> bool {
        self.holders[part].is_some_and(|by| by.part == holder)
    }

    /// Pairs of a node and one that holds it, those with fewer joints before them first. `nodes` says for each part which
    /// one stands for it.
    pub fn outwards(&self, nodes: &[usize]) -> Vec<(usize, usize)> {
        let held = self.holders.iter().enumerate().filter_map(|(part, holder)| Some((part, holder.as_ref()?.part)));
        let mut held: Vec<(usize, usize)> = held.filter(|(part, holder)| nodes[*part] != nodes[*holder]).collect();
        held.sort_by_key(|(part, _)| self.depths[*part]);
        held.into_iter().map(|(part, holder)| (nodes[part], nodes[holder])).collect()
    }
}
