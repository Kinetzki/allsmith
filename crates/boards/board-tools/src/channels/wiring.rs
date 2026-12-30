//! What hangs on which net, and what tracks join.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{NetName, reading_order};
use allsmith_electronics_state::{BoardState, FootprintOwner, PlacedFootprint};

/// A pad, by the position of its component and its own in the footprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin {
    pub part: usize,
    pub pad: usize,
}

/// What a pad is, no matter to which component it belongs: the kind of the component and the position of the pad.
pub type Role = (usize, usize);

pub struct Wiring<'a> {
    /// In the order in which people read their references.
    pub parts: Vec<&'a PlacedFootprint>,
    /// Of each component the position of the first one with the same footprint.
    pub kinds: Vec<usize>,
    pins: HashMap<&'a NetName, Vec<Pin>>,
}

impl<'a> Wiring<'a> {
    pub fn new(state: &'a BoardState) -> Self {
        let mut parts: Vec<_> = state.footprints.iter().map(AsRef::as_ref).collect();
        parts.sort_by_cached_key(|placed| (reading_order(&placed.reference), placed.owner));
        let mut firsts: Vec<usize> = Vec::new();
        let kinds = parts.iter().enumerate().map(|(index, part)| {
            let known = firsts.iter().copied().find(|first| is_alike(parts[*first], part));
            known.unwrap_or_else(|| {
                firsts.push(index);
                index
            })
        });
        let kinds = kinds.collect();
        let mut pins: HashMap<_, Vec<_>> = HashMap::new();
        for (part, placed) in parts.iter().enumerate() {
            for (pad, net) in placed.nets.iter().enumerate() {
                if let Some(net) = net {
                    pins.entry(net).or_default().push(Pin { part, pad });
                }
            }
        }
        Self { parts, kinds, pins }
    }

    /// Every net with its pins.
    pub fn nets(&self) -> impl Iterator<Item = (&'a NetName, &[Pin])> {
        self.pins.iter().map(|(net, pins)| (*net, pins.as_slice()))
    }

    /// In the order of the components.
    pub fn on(&self, net: &NetName) -> &[Pin] {
        self.pins.get(net).map_or(&[], Vec::as_slice)
    }

    pub fn net(&self, pin: Pin) -> Option<&'a NetName> {
        self.parts[pin.part].nets.get(pin.pad)?.as_ref()
    }

    /// Sorted, so that equal ones are easy to see.
    pub fn roles<'p>(&self, pins: impl IntoIterator<Item = &'p Pin>) -> Vec<Role> {
        let mut roles: Vec<_> = pins.into_iter().map(|pin| self.role(*pin)).collect();
        roles.sort_unstable();
        roles
    }

    pub fn role(&self, pin: Pin) -> Role {
        (self.kinds[pin.part], pin.pad)
    }

    /// A mounting hole and the like has no counterpart, because the circuit does not know it.
    pub fn is_component(&self, part: usize) -> bool {
        matches!(self.parts[part].owner, FootprintOwner::Component(_))
    }
}

/// Which components tracks and vias join with one another.
pub struct Joints {
    /// The components on each piece of copper.
    pieces: Vec<BTreeSet<usize>>,
    /// Of each component the pieces that it is on.
    of: Vec<Vec<usize>>,
}

impl Joints {
    /// On these nets. What only areas join does not count, because they often join everything.
    pub fn new<'n>(wiring: &Wiring, copper: &Copper, nets: impl Iterator<Item = &'n NetName>) -> Self {
        let copper = copper.with_areas(&[]);
        let places = wiring.parts.iter().enumerate().map(|(part, placed)| (placed.owner, part));
        let places: HashMap<_, _> = places.collect();
        let part = |shape: &usize| places.get(&copper.shapes()[*shape].item.owner()?).copied();
        let pieces = nets.flat_map(|net| copper.groups(net));
        let pieces = pieces.map(|piece| piece.shapes.iter().filter_map(part).collect::<BTreeSet<_>>());
        let pieces: Vec<_> = pieces.filter(|parts| parts.len() > 1).collect();
        let mut of = vec![Vec::new(); wiring.parts.len()];
        for (piece, parts) in pieces.iter().enumerate() {
            parts.iter().for_each(|part| of[*part].push(piece));
        }
        Self { pieces, of }
    }

    pub fn are_joined(&self, one: usize, other: usize) -> bool {
        self.of[one].iter().any(|piece| self.of[other].contains(piece))
    }

    /// All others that are joined with this one.
    pub fn with(&self, part: usize) -> impl Iterator<Item = usize> {
        let all = self.of[part].iter().flat_map(|piece| &self.pieces[*piece]).copied();
        all.filter(move |other| *other != part)
    }
}

/// Whether both have the same footprint. A project can hold the same one twice.
fn is_alike(a: &PlacedFootprint, b: &PlacedFootprint) -> bool {
    let (a, b) = (&a.footprint, &b.footprint);
    Arc::ptr_eq(a, b) || a.id == b.id || (&a.pads, &a.drawings) == (&b.pads, &b.drawings)
}
