//! One attempt to find a component for each of the chosen ones.

use std::{
    collections::{HashMap, HashSet},
    vec,
};

use allsmith_electronics_model::{Motion, NetName};

use super::{
    difference::Difference,
    motion,
    pattern::{Group, Pattern},
    wiring::Pin,
};

pub struct Attempt<'s, 'a> {
    pattern: &'s Pattern<'a>,
    is_free: Vec<bool>,
    /// Takes a chosen component to where its counterpart is to be expected, and the way back.
    motions: Option<[Motion; 2]>,
    /// In the order of the chosen ones.
    partners: Vec<Option<usize>>,
    nets: HashMap<&'a NetName, &'a NetName>,
    /// What stands for a net already.
    taken: HashSet<&'a NetName>,
    /// So often another component may still be tried.
    pub steps: usize,
    is_wanted: &'s (dyn Fn() -> bool + Sync),
    pub furthest: Furthest<'a>,
}

/// Where an attempt came to an end.
pub struct Furthest<'a> {
    /// How many of the chosen components had a counterpart by then.
    pub known: usize,
    /// These counterparts, and what was tried last.
    pub involved: Vec<usize>,
    pub why: Difference<'a>,
}

/// A component that may stand for a chosen one, with the nets that would then stand for others.
struct Choice<'a> {
    part: usize,
    nets: Vec<[&'a NetName; 2]>,
}

/// One chosen component on the way to a group.
struct Level<'a> {
    place: usize,
    choices: vec::IntoIter<Choice<'a>>,
    taken: Option<Choice<'a>>,
    failed: Vec<usize>,
}

/// Where something stands that may belong to a group, the best first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Standing {
    /// Where the group is to be, or joined with it by tracks.
    Here,
    /// It has no place yet.
    Nowhere,
    Elsewhere,
}

impl<'s, 'a> Attempt<'s, 'a> {
    pub fn new(
        pattern: &'s Pattern<'a>,
        is_free: Vec<bool>,
        steps: usize,
        is_wanted: &'s (dyn Fn() -> bool + Sync),
    ) -> Self {
        let partners = vec![None; pattern.chosen.len()];
        let (motions, nets, taken) = Default::default();
        let furthest = Furthest { known: 0, involved: Vec::new(), why: Difference::TooMuch };
        Self { pattern, is_free, motions, partners, nets, taken, steps, is_wanted, furthest }
    }

    /// The group in which `other` stands for the first of the chosen components to be looked at.
    pub fn group_of(&mut self, first: usize, other: usize) -> Option<Group<'a>> {
        let nets = self.compare(first, other).map_err(|difference| self.furthest.why = difference).ok()?;
        let place = self.pattern.chosen.iter().position(|part| *part == first)?;
        self.take(place, &Choice { part: other, nets });
        let [own, its] = [first, other].map(|part| self.pattern.wiring.parts[part]);
        self.motions = (own.is_placed && its.is_placed).then(|| [motion(own, its), motion(its, own)]);
        if !self.complete() {
            if self.steps == 0 {
                self.furthest.why = Difference::TooMuch;
            }
            return None;
        }
        Some(Group { partners: self.partners.iter().copied().collect::<Option<_>>()?, nets: self.nets.clone() })
    }

    /// Whether all others have found a counterpart, too.
    fn complete(&mut self) -> bool {
        let mut levels: Vec<Level> = Vec::new();
        while let Some(place) = self.next() {
            let choices = self.choices(place).into_iter();
            levels.push(Level { place, choices, taken: None, failed: Vec::new() });
            while !levels.last_mut().is_some_and(|level| self.go_on(level)) {
                levels.pop();
                if levels.is_empty() {
                    return false;
                }
            }
        }
        true
    }

    /// The one for which the fewest come into question.
    fn next(&self) -> Option<usize> {
        let Pattern { wiring, chosen, .. } = self.pattern;
        let open = (0..chosen.len()).filter(|place| self.partners[*place].is_none());
        open.min_by_key(|place| self.narrowest(chosen[*place]).map_or(usize::MAX, |(_, net)| wiring.on(net).len()))
    }

    /// Of the nets that are known already the one with the least on it, and the pad that is to be there.
    fn narrowest(&self, part: usize) -> Option<(usize, &'a NetName)> {
        let wiring = &self.pattern.wiring;
        let pads = 0..wiring.parts[part].footprint.pads.len();
        let known = pads.filter_map(|pad| Some((pad, *self.nets.get(wiring.net(Pin { part, pad })?)?)));
        known.min_by_key(|(_, net)| wiring.on(net).len())
    }

    /// The best ones first.
    fn choices(&mut self, place: usize) -> Vec<Choice<'a>> {
        let Pattern { wiring, chosen, .. } = self.pattern;
        let (part, narrowest) = (chosen[place], self.narrowest(chosen[place]));
        let others: Vec<_> = match narrowest {
            Some((pad, net)) => wiring.on(net).iter().filter(|pin| pin.pad == pad).map(|pin| pin.part).collect(),
            None => (0..wiring.parts.len()).collect(),
        };
        let mut why = None;
        let mut choices = Vec::new();
        for other in
            others.into_iter().filter(|other| self.is_free[*other] && wiring.kinds[*other] == wiring.kinds[part])
        {
            match self.compare(part, other) {
                Ok(_) if self.serves_others(part, other) => {}
                Ok(nets) => choices.push(Choice { part: other, nets }),
                Err(difference) => why = why.or(Some(difference)),
            }
        }
        let known = self.partners.iter().flatten().count();
        if choices.is_empty() && known > self.furthest.known {
            let why = why.unwrap_or(Difference::Nothing { own: part, on: narrowest.map(|(_, net)| net) });
            let tried = if let Difference::Pad { its, .. } = why { Some(its.part) } else { None };
            let involved = self.partners.iter().flatten().copied().chain(tried).collect();
            self.furthest = Furthest { known, involved, why };
        }
        choices.sort_by_cached_key(|choice| self.rank(part, choice));
        choices
    }

    /// Nets that are the same for all groups stay the same if they can. Then the value counts, and at last how far the
    /// component is from where it is to be, in nanometres.
    fn rank(&self, part: usize, choice: &Choice) -> (usize, bool, Standing, i64) {
        let [own, other] = [part, choice.part].map(|part| self.pattern.wiring.parts[part]);
        let others = choice.nets.iter().filter(|[own, its]| own != its).count();
        let expected = self.motions.filter(|_| own.is_placed && other.is_placed).map(|[there, _]| there.point(own.at));
        let away = expected.map_or(0, |expected| expected.distance(other.at) as i64);
        (others, own.value != other.value, self.standing(choice.part), away)
    }

    fn standing(&self, other: usize) -> Standing {
        let Pattern { wiring, joints, .. } = self.pattern;
        let placed = wiring.parts[other];
        if !placed.is_placed {
            return Standing::Nowhere;
        }
        let place = self.motions.map(|[_, back]| back.point(placed.at));
        let is_among = place.zip(self.pattern.region()).is_some_and(|(place, region)| region.contains(place));
        if is_among || self.partners.iter().flatten().any(|partner| joints.are_joined(*partner, other)) {
            Standing::Here
        } else {
            Standing::Elsewhere
        }
    }

    /// If all groups share its nets, nothing tells to which of them a component belongs. One that tracks join with
    /// something that can be in no such group is needed there.
    fn serves_others(&self, part: usize, other: usize) -> bool {
        let Pattern { wiring, joints, .. } = self.pattern;
        let nets = |part: usize| &wiring.parts[part].nets;
        let can_be_here = |joined: usize| {
            self.is_free[joined]
                && self.pattern.has_like(joined)
                && nets(joined).iter().all(|net| nets(other).contains(net))
        };
        nets(part) == nets(other) && !joints.with(other).all(can_be_here) && self.standing(other) == Standing::Elsewhere
    }

    /// Tries the next choice of this level in the place of the last one. Tells whether there was one.
    fn go_on(&mut self, level: &mut Level<'a>) -> bool {
        if let Some(choice) = level.taken.take() {
            self.partners[level.place] = None;
            self.is_free[choice.part] = true;
            for [own, its] in choice.nets {
                self.nets.remove(own);
                self.taken.remove(its);
            }
            level.failed.push(choice.part);
        }
        if !(self.is_wanted)() {
            self.steps = 0;
        }
        let parts = &self.pattern.wiring.parts;
        // What is wired in exactly the same way would fail in the same way.
        let is_same = |a: usize, b: usize| parts[a].nets == parts[b].nets && parts[a].value == parts[b].value;
        let mut left = level.choices.by_ref().take_while(|_| self.steps > 0);
        let next = left.find(|choice| !level.failed.iter().any(|failed| is_same(*failed, choice.part)));
        let Some(choice) = next else { return false };
        self.steps -= 1;
        self.take(level.place, &choice);
        level.taken = Some(choice);
        true
    }

    fn take(&mut self, place: usize, choice: &Choice<'a>) {
        self.partners[place] = Some(choice.part);
        self.is_free[choice.part] = false;
        for [own, its] in &choice.nets {
            self.nets.insert(own, its);
            self.taken.insert(its);
        }
    }

    /// The nets that would stand for others if this component stood for the chosen one, or what speaks against it.
    fn compare(&self, part: usize, other: usize) -> Result<Vec<[&'a NetName; 2]>, Difference<'a>> {
        let wiring = &self.pattern.wiring;
        let mut new: Vec<[&NetName; 2]> = Vec::new();
        for pad in 0..wiring.parts[part].footprint.pads.len() {
            let pins = [part, other].map(|part| Pin { part, pad });
            let nets = pins.map(|pin| wiring.net(pin));
            let of_own = |own: &NetName| new.iter().find(|[known, _]| *known == own).map(|[_, its]| *its);
            let expected = nets[0].and_then(|own| self.nets.get(own).copied().or_else(|| of_own(own)));
            match nets {
                [None, None] => {}
                [Some(_), Some(its)] if expected == Some(its) => {}
                [Some(own), Some(its)]
                    if expected.is_none()
                        && !self.taken.contains(its)
                        && !new.iter().any(|[_, taken]| *taken == its) =>
                {
                    if !self.pattern.fits(own, its) {
                        return Err(Difference::Net { own, its });
                    }
                    new.push([own, its]);
                }
                _ => return Err(Difference::Pad { own: pins[0], its: pins[1], expected }),
            }
        }
        Ok(new)
    }
}
