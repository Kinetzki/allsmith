//! Says what keeps a group from being like the chosen one.

use allsmith_electronics_model::NetName;

use super::{pattern::Pattern, wiring::Pin};
use crate::{Remark, part};

/// Components by their positions in the wiring.
#[derive(Debug, Clone, Copy)]
pub enum Difference<'a> {
    /// None of the other components has this footprint.
    Alone,
    /// A pad that is not on the net where it should be.
    Pad { own: Pin, its: Pin, expected: Option<&'a NetName> },
    /// Something is missing on the net that would stand for one of the chosen components, or there is more on it.
    Net { own: &'a NetName, its: &'a NetName },
    /// Nothing is left that could stand for this one.
    Nothing { own: usize, on: Option<&'a NetName> },
    /// So much is wired alike that the search was given up.
    TooMuch,
}

impl Difference<'_> {
    /// `other` would stand for `first`, which is one of the chosen components.
    pub fn remark(&self, pattern: &Pattern, [first, other]: [usize; 2]) -> Remark {
        let name = |part: usize| part::name(pattern.wiring.parts[part]);
        let (reason, at) = match *self {
            Self::Alone => ("has a footprint that only chosen components have".to_owned(), None),
            Self::Pad { own, its, expected } => {
                let pad = &pattern.wiring.parts[own.part].footprint.pads[own.pad].number;
                let has = if own.part == first {
                    format!("has pad {pad}")
                } else {
                    format!("has {} for {}, with pad {pad}", name(its.part), name(own.part))
                };
                let on = pattern.wiring.net(its).map_or("no net".to_owned(), ToString::to_string);
                let instead = match (pattern.wiring.net(own), expected) {
                    (None, _) => "no net".to_owned(),
                    (Some(_), Some(expected)) => expected.to_string(),
                    (Some(own), None) => format!("a net like {own}"),
                };
                (format!("{has} on {on} instead of {instead}"), Some(its.part))
            }
            Self::Net { own, its } => {
                let [missing, more] = pattern.missing_and_more(own, its);
                match (missing.first(), instead_of(pattern, missing.first(), &more, pattern.is_inner(own))) {
                    (Some(own), Some(other)) if pattern.wiring.kinds[own.part] == pattern.wiring.kinds[other.part] => {
                        let [own_pad, pad] =
                            [own, &other].map(|pin| &pattern.wiring.parts[pin.part].footprint.pads[pin.pad].number);
                        let (own, name) = (name(own.part), name(other.part));
                        (
                            format!("has {name} for {own}, with pad {pad} on {its} instead of pad {own_pad}"),
                            Some(other.part),
                        )
                    }
                    (Some(own), Some(other)) => {
                        let (own, name) = (name(own.part), name(other.part));
                        (format!("has {name} on {its}, which has another footprint than {own}"), Some(other.part))
                    }
                    (Some(pin), None) => (format!("has nothing like {} on {its}", name(pin.part)), None),
                    (None, Some(other)) => (
                        format!("has {} on {its}, and nothing like it is on {own}", name(other.part)),
                        Some(other.part),
                    ),
                    (None, None) => (format!("has {its} in common with the chosen components, unlike {own}"), None),
                }
            }
            Self::Nothing { own, on: Some(net) } => (format!("has nothing like {} on {net}", name(own)), None),
            Self::Nothing { own, on: None } => (format!("has nothing like {}", name(own)), None),
            Self::TooMuch => {
                ("was not compared to the end, because too much is wired in the same way".to_owned(), None)
            }
        };
        let items = [Some(other), at.filter(|at| *at != other)].into_iter().flatten();
        let items = items.map(|part| part::item(pattern.wiring.parts[part].owner)).collect();
        Remark { items, what: name(other), reason }
    }
}

/// Which of the pins that are too many is probably meant for the one that is missing. On a net that leads to something
/// else, anything can hang.
fn instead_of(pattern: &Pattern, missing: Option<&Pin>, more: &[Pin], is_inner: bool) -> Option<Pin> {
    let Some(missing) = missing else { return more.first().copied() };
    let likeness = |pin: &Pin| pattern.likeness(missing.part, pin.part);
    let nearest = more.iter().rev().max_by_key(|pin| likeness(pin)).copied();
    nearest.filter(|pin| is_inner || likeness(pin) == (true, true))
}
