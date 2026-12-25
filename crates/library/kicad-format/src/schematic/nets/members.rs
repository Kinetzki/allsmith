//! The nets that a bus holds, as `SCH_CONNECTION::ConfigureFromLabel` finds them.

use std::{
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

use crate::buses::{self, Bus};

/// What all buses of a schematic may hold together, each time that one is named. One name can stand for four billion.
const MAX_MEMBERS: usize = 1_000_000;

/// A bus and its nets, one after the other.
#[derive(Debug, PartialEq)]
pub(super) struct Members {
    /// Whether they are numbered.
    pub is_vector: bool,
    pub all: Vec<Member>,
    /// The place of each name, without that of the group.
    by_name: HashMap<Rc<str>, usize>,
}

#[derive(Debug, PartialEq)]
pub(super) struct Member {
    /// Such as `USB.DP`.
    pub name: Rc<str>,
    /// Without the name of the group.
    local: Rc<str>,
    /// Among the numbered nets that it belongs to. 0 for a net that stands alone in a group.
    place: usize,
}

impl Members {
    /// Which net of this bus is meant by one of another that is connected to it, as in
    /// `CONNECTION_GRAPH::matchBusMember`: in numbered nets that at the same place, in a group that of the same name.
    pub fn like(&self, other: &Member) -> Option<usize> {
        let by_place = || (other.place < self.all.len()).then_some(other.place);
        if self.is_vector { by_place() } else { self.by_name.get(&other.local).copied().or_else(by_place) }
    }
}

/// Reads the names of buses.
pub(super) struct BusReader<'a> {
    /// The members that stand for the name of each alias.
    aliases: BTreeMap<&'a str, &'a [String]>,
    known: HashMap<Rc<str>, Option<Rc<Members>>>,
    left: usize,
}

/// The buses of a schematic hold too many nets.
#[derive(Debug, PartialEq)]
pub(super) struct TooMany;

impl TooMany {
    pub fn reason(&self) -> String {
        format!("with this one, the buses of the schematic hold more than {MAX_MEMBERS} nets")
    }
}

impl<'a> BusReader<'a> {
    pub fn new(aliases: BTreeMap<&'a str, &'a [String]>) -> Self {
        Self { aliases, known: HashMap::new(), left: MAX_MEMBERS }
    }

    /// None for the name of a single net.
    pub fn read(&mut self, name: &Rc<str>) -> Result<Option<Rc<Members>>, TooMany> {
        if let Some(known) = self.known.get(name) {
            let known = known.clone();
            self.count(known.as_ref().map_or(0, |members| members.all.len()))?;
            return Ok(known);
        }
        let members = match buses::parse(name) {
            None => None,
            Some(Bus::Vector { name, numbers, suffix }) => {
                let all = self.numbered("", &name, numbers.into_inner(), &suffix)?;
                Some(members(true, all))
            }
            Some(Bus::Group { name, members: listed }) => Some(members(false, self.grouped(&name, &listed)?)),
        }
        .map(Rc::new);
        self.known.insert(Rc::clone(name), members.clone());
        Ok(members)
    }

    fn count(&mut self, count: usize) -> Result<(), TooMany> {
        self.left = self.left.checked_sub(count).ok_or(TooMany)?;
        Ok(())
    }

    fn numbered(
        &mut self,
        prefix: &str,
        name: &str,
        (first, last): (u32, u32),
        suffix: &str,
    ) -> Result<Vec<Member>, TooMany> {
        self.count((last - first) as usize + 1)?;
        let member = |(place, number): (usize, u32)| {
            let local: Rc<str> = format!("{name}{number}{suffix}").into();
            Member { name: with_prefix(prefix, &local), local, place }
        };
        Ok((0..).zip(first..=last).map(member).collect())
    }

    fn grouped(&mut self, group: &str, listed: &[String]) -> Result<Vec<Member>, TooMany> {
        let prefix = if group.is_empty() { String::new() } else { format!("{group}.") };
        let mut all = Vec::new();
        for item in listed {
            let alias = self.aliases.get(item.as_str()).copied();
            // KiCad looks an alias up once: one within another is a net of that name.
            for item in alias.unwrap_or(std::slice::from_ref(item)) {
                if let Some(Bus::Vector { name, numbers, suffix }) = buses::parse(item) {
                    all.extend(self.numbered(&prefix, &name, numbers.into_inner(), &suffix)?);
                } else {
                    self.count(1)?;
                    let local: Rc<str> = item.as_str().into();
                    all.push(Member { name: with_prefix(&prefix, &local), local, place: 0 });
                }
            }
        }
        Ok(all)
    }
}

fn with_prefix(prefix: &str, local: &Rc<str>) -> Rc<str> {
    if prefix.is_empty() { Rc::clone(local) } else { format!("{prefix}{local}").into() }
}

fn members(is_vector: bool, all: Vec<Member>) -> Members {
    let mut by_name = HashMap::with_capacity(all.len());
    for (index, member) in all.iter().enumerate() {
        by_name.entry(Rc::clone(&member.local)).or_insert(index);
    }
    Members { is_vector, all, by_name }
}
