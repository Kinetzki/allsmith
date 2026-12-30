//! The chosen components, and what others have to be like to stand for them (D159).

use std::collections::{BTreeSet, HashMap, HashSet};

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Bounds, NetName};
use allsmith_electronics_state::{BoardState, FootprintOwner, PlacedFootprint};

use super::{
    copper::BESIDE,
    wiring::{Joints, Pin, Role, Wiring},
};
use crate::{
    ToolError,
    part::{name, parts},
};

/// The chosen components and what joins them.
pub struct Pattern<'a> {
    pub wiring: Wiring<'a>,
    /// On the nets of the chosen components.
    pub joints: Joints,
    /// In the order of their references.
    pub chosen: Vec<usize>,
    /// The one with the most pads, of several the one that takes up the most room.
    pub main: usize,
    /// Around the chosen components that stand on the board.
    room: Option<Bounds>,
    /// Which footprints they have.
    kinds: HashSet<usize>,
    /// Every net that they are on.
    wires: HashMap<&'a NetName, Wire>,
    /// What all other footprints have on each net.
    others: HashMap<&'a NetName, Vec<Role>>,
}

struct Wire {
    /// Whether nothing but chosen components hangs on it.
    is_inner: bool,
    roles: Vec<Role>,
}

/// Components that are wired like the chosen ones.
pub struct Group<'a> {
    /// In the order of the chosen ones.
    pub partners: Vec<usize>,
    /// What each net of the chosen ones is here.
    pub nets: HashMap<&'a NetName, &'a NetName>,
}

impl<'a> Pattern<'a> {
    pub fn new(state: &'a BoardState, copper: &Copper, names: &[String]) -> Result<Self, ToolError> {
        let parts = parts(state, names, 1)?;
        if let Some(loose) = parts.iter().find(|part| matches!(part.placed.owner, FootprintOwner::Loose(_))) {
            let reason = format!("names {}, which is not in the circuit", name(loose.placed));
            return Err(ToolError::invalid("components", reason));
        }
        let wiring = Wiring::new(state);
        let owners: HashSet<_> = parts.iter().map(|part| part.placed.owner).collect();
        let chosen: Vec<_> =
            (0..wiring.parts.len()).filter(|part| owners.contains(&wiring.parts[*part].owner)).collect();
        let size = |place: &usize| {
            let bounds = parts[*place].own_bounds();
            (parts[*place].placed.footprint.pads.len(), i128::from(bounds.width()) * i128::from(bounds.height()))
        };
        let main = (0..chosen.len()).rev().max_by_key(size).map(|place| chosen[place]).unwrap_or_default();
        let standing = parts.iter().filter(|part| part.placed.is_placed);
        let room = standing.map(|part| part.bounds()).reduce(Bounds::and);

        let (mut wires, mut others) = (HashMap::new(), HashMap::new());
        for (net, pins) in wiring.nets() {
            let (own, beside): (Vec<Pin>, Vec<Pin>) = pins.iter().partition(|pin| chosen.contains(&pin.part));
            if !own.is_empty() {
                wires.insert(net, Wire { is_inner: beside.is_empty(), roles: wiring.roles(&own) });
            }
            others.insert(net, wiring.roles(&beside));
        }
        let joints = Joints::new(&wiring, copper, wires.keys().copied());
        let kinds = chosen.iter().map(|part| wiring.kinds[*part]).collect();
        Ok(Self { wiring, joints, chosen, main, room, kinds, wires, others })
    }

    pub fn is_chosen(&self, part: usize) -> bool {
        self.chosen.contains(&part)
    }

    /// Whether it has the footprint of a chosen component.
    pub fn has_like(&self, part: usize) -> bool {
        self.kinds.contains(&self.wiring.kinds[part])
    }

    pub fn has_net(&self, net: &NetName) -> bool {
        self.wires.contains_key(net)
    }

    pub fn is_inner(&self, net: &NetName) -> bool {
        self.wires.get(net).is_some_and(|wire| wire.is_inner)
    }

    /// Every net that the chosen components are on, and whether nothing else hangs on it.
    pub fn nets(&self) -> impl Iterator<Item = (&'a NetName, bool)> {
        self.wires.iter().map(|(net, wire)| (*net, wire.is_inner))
    }

    /// Where something has to stand to be among the chosen components.
    pub fn region(&self) -> Option<Bounds> {
        self.room.map(|room| room.grown(BESIDE))
    }

    /// How far the chosen components reach, in nanometres.
    pub fn reach(&self) -> i64 {
        self.room.map_or(0, |room| room.width().max(room.height()))
    }

    /// Among the chosen ones.
    pub fn place_of_main(&self) -> usize {
        self.chosen.iter().position(|part| *part == self.main).unwrap_or_default()
    }

    /// Which component of a group stands for the main one.
    pub fn like_main(&self, group: &Group) -> &'a PlacedFootprint {
        self.wiring.parts[group.partners[self.place_of_main()]]
    }

    /// Components that were not chosen, although each of these groups has one like them.
    pub fn beside(&self, groups: &[Group<'a>]) -> Vec<usize> {
        if groups.is_empty() {
            return Vec::new();
        }
        let wiring = &self.wiring;
        let used: HashSet<usize> =
            groups.iter().flat_map(|group| &group.partners).chain(&self.chosen).copied().collect();
        let is_open = |part: usize| wiring.is_component(part) && !used.contains(&part);
        // What hangs on a net of all groups belongs to none of them.
        let is_own = |net: &&&NetName| groups.iter().all(|group| group.nets[**net] != **net);
        let has_like = |group: &Group<'a>, pin: Pin, net: &NetName| {
            let mut others = wiring.on(group.nets[net]).iter().filter(|other| other.pad == pin.pad);
            others
                .any(|other| other.part != pin.part && is_open(other.part) && self.is_like(group, pin.part, other.part))
        };
        let beside = self.wires.keys().filter(is_own).flat_map(|net| {
            let pins = wiring.on(net).iter().filter(|pin| is_open(pin.part));
            pins.filter(|pin| groups.iter().all(|group| has_like(group, **pin, net))).map(|pin| pin.part)
        });
        beside.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Whether the other component would do for this one that is not among the chosen ones.
    fn is_like(&self, group: &Group<'a>, part: usize, other: usize) -> bool {
        let pads = 0..self.wiring.parts[part].footprint.pads.len();
        let mut nets = pads.map(|pad| [part, other].map(|part| self.wiring.net(Pin { part, pad })));
        self.wiring.kinds[part] == self.wiring.kinds[other]
            && nets.all(|nets| match nets {
                [Some(own), Some(its)] => group.nets.get(own).is_none_or(|known| *known == its),
                [own, its] => own.is_none() && its.is_none(),
            })
    }

    /// Whether the chosen components find on the other net what they have on their own, and nothing more than that if
    /// it leads to nothing else.
    pub fn fits(&self, own: &NetName, its: &NetName) -> bool {
        let (wire, roles) = (&self.wires[own], &self.others[its]);
        if wire.is_inner {
            return !self.wires.contains_key(its) && *roles == wire.roles;
        }
        let mut roles = roles.iter();
        wire.roles.iter().all(|role| roles.any(|other| other == role))
    }

    /// Whether at least half of its pads do not fit those of the main component, each looked at by itself.
    pub fn is_rather_unlike_main(&self, other: usize) -> bool {
        2 * self.fitting(other) <= self.wiring.parts[self.main].footprint.pads.len()
    }

    /// How many of its pads would do for those of the main component, each looked at by itself.
    pub fn fitting(&self, other: usize) -> usize {
        let pads = 0..self.wiring.parts[self.main].footprint.pads.len();
        let nets = pads.map(|pad| [self.main, other].map(|part| self.wiring.net(Pin { part, pad })));
        let fitting = nets.filter(|nets| match nets {
            [Some(own), Some(its)] => self.fits(own, its),
            [own, its] => own.is_none() && its.is_none(),
        });
        fitting.count()
    }

    /// Pins of the chosen components on their net without a like on the other one, and pins there that are too many.
    pub fn missing_and_more(&self, own: &NetName, its: &NetName) -> [Vec<Pin>; 2] {
        let wiring = &self.wiring;
        let mut more: Vec<_> = wiring.on(its).iter().copied().filter(|pin| !self.is_chosen(pin.part)).collect();
        let mut missing: Vec<_> = wiring.on(own).iter().copied().filter(|pin| self.is_chosen(pin.part)).collect();
        missing.retain(|pin| {
            let like = (0..more.len()).rev().filter(|other| wiring.role(more[*other]) == wiring.role(*pin));
            let nearest = like.max_by_key(|other| self.likeness(pin.part, more[*other].part));
            nearest.map(|place| more.remove(place)).is_none()
        });
        [missing, more]
    }

    /// Whether both are parts of the same sort, going by the letters of their references, and whether their values are
    /// the same.
    pub fn likeness(&self, own: usize, other: usize) -> (bool, bool) {
        let [own, other] = [own, other].map(|part| self.wiring.parts[part]);
        let [own_letters, letters] =
            [own, other].map(|placed| placed.reference.trim_end_matches(|letter: char| letter.is_ascii_digit()));
        (own_letters == letters, own.value == other.value)
    }
}
