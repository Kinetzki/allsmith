//! Which nets belong to which class. A net can be in several, whose values then complete each other.

pub(crate) mod patterns;

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{Length, NamedClass, NetClass, NetName, check, limits::MAX_NAME_CHARS};
use serde::Deserialize;

use self::patterns::{PatternEntry, Patterns};
use super::or_default;
use crate::escapes;

/// KiCad's name for the class of every net that no other class claims.
const USUAL: &str = "Default";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct NetSettings {
    #[serde(deserialize_with = "or_default")]
    classes: Vec<ClassEntry>,
    #[serde(deserialize_with = "or_default")]
    netclass_patterns: Vec<PatternEntry>,
    #[serde(deserialize_with = "or_default")]
    netclass_assignments: BTreeMap<String, Assignment>,
}

#[derive(Deserialize)]
struct ClassEntry {
    name: String,
    /// The lowest number counts first. Files of KiCad 8 have none and go by the order.
    priority: Option<i64>,
    clearance: Option<Length>,
    track_width: Option<Length>,
    via_diameter: Option<Length>,
    via_drill: Option<Length>,
}

/// KiCad 8 knows only one class for each net.
#[derive(Deserialize)]
#[serde(untagged)]
enum Assignment {
    One(String),
    Several(Vec<String>),
}

pub struct Classes {
    usual: NetClass,
    /// The one that counts first comes first.
    others: Vec<ClassEntry>,
    assigned: BTreeMap<String, Vec<String>>,
    patterns: Patterns,
}

impl Default for Classes {
    fn default() -> Self {
        Self::new(NetSettings::default()).0
    }
}

impl Classes {
    /// Also says in words what could not be taken over.
    pub fn new(settings: NetSettings) -> (Self, Vec<String>) {
        let NetSettings { classes, netclass_patterns, netclass_assignments } = settings;
        let mut refusals = Vec::new();
        let mut is_sound = |name: &str, class: NetClass| match check::net_class(&class) {
            Ok(()) => true,
            Err(error) => {
                refusals.push(format!("the net class {name}: {error}"));
                false
            }
        };
        let (usual, mut others): (Vec<_>, Vec<_>) = classes.into_iter().partition(|class| class.name == USUAL);
        let usual = usual.last().map(|class| completed([class], NetClass::default()));
        let usual = usual.filter(|class| is_sound(USUAL, *class)).unwrap_or_default();
        for (index, class) in others.iter_mut().enumerate() {
            class.priority.get_or_insert(index as i64);
        }
        others.sort_by(|a, b| (a.priority, &a.name).cmp(&(b.priority, &b.name)));
        others.retain(|class| is_sound(&class.name, completed([class], usual)));

        let assigned = netclass_assignments.into_iter().map(|(net, names)| {
            let names = match names {
                Assignment::One(name) => vec![name],
                Assignment::Several(names) => names,
            };
            (escapes::plain(&net).into_owned(), names.into_iter().filter(|name| !name.is_empty()).collect())
        });
        let assigned = assigned.collect();
        let patterns = Patterns::new(netclass_patterns).unwrap_or_else(|reason| {
            refusals.push(format!("the patterns for net classes: {reason}"));
            Patterns::default()
        });
        (Self { usual, others, assigned, patterns }, refusals)
    }

    /// How many there are besides the usual one.
    pub fn named(&self) -> usize {
        self.others.len()
    }

    pub fn usual(&self) -> NetClass {
        self.usual
    }

    /// Every class of the project, also those without nets, and one more for every combination that a net has.
    pub fn for_nets<'n>(&self, nets: impl Iterator<Item = &'n NetName>) -> Vec<NamedClass> {
        let alone = self.others.iter().map(|class| (vec![class.name.as_str()], BTreeSet::new()));
        let mut groups: BTreeMap<Vec<&str>, BTreeSet<&NetName>> = alone.collect();
        for net in nets {
            let names = self.classes_of(net.as_str());
            if !names.is_empty() {
                groups.entry(names).or_default().insert(net);
            }
        }
        let mut taken = BTreeSet::new();
        let named = groups.into_iter().map(|(names, nets)| NamedClass {
            name: free_name(&names.join(", "), &mut taken),
            class: self.values(&names),
            nets: nets.into_iter().cloned().collect(),
        });
        named.collect()
    }

    /// The one that counts first comes first. A class that the project names but does not describe comes last.
    fn classes_of(&self, net: &str) -> Vec<&str> {
        let assigned = self.assigned.get(net).into_iter().flatten().map(String::as_str);
        let names: BTreeSet<&str> = assigned.chain(self.patterns.classes_of(net)).collect();
        let place = |name: &str| self.others.iter().position(|class| class.name == name).unwrap_or(usize::MAX);
        let mut names: Vec<&str> = names.into_iter().filter(|name| *name != USUAL).collect();
        names.sort_by_key(|name| place(name));
        names
    }

    fn values(&self, names: &[&str]) -> NetClass {
        let described = || names.iter().filter_map(|name| self.others.iter().find(|class| class.name == *name));
        let together = completed(described(), self.usual);
        // One class can bring a hole that is too large for the vias of another.
        if check::net_class(&together).is_ok() { together } else { completed(described().take(1), self.usual) }
    }
}

/// Each value comes from the first class that has one.
fn completed<'c>(classes: impl IntoIterator<Item = &'c ClassEntry>, usual: NetClass) -> NetClass {
    let classes: Vec<_> = classes.into_iter().collect();
    let first = |value: fn(&ClassEntry) -> Option<Length>, usual: Length| {
        classes.iter().find_map(|class| value(class)).unwrap_or(usual)
    };
    NetClass {
        clearance: first(|class| class.clearance, usual.clearance),
        track_width: first(|class| class.track_width, usual.track_width),
        via_diameter: first(|class| class.via_diameter, usual.via_diameter),
        via_hole: first(|class| class.via_drill, usual.via_hole),
        ..usual
    }
}

/// A name that a document can hold and that no other class has.
fn free_name(name: &str, taken: &mut BTreeSet<String>) -> String {
    let cut = |at_most: usize| -> String {
        let name: String = name.chars().filter(|letter| !letter.is_control()).take(at_most).collect();
        name.trim().to_owned()
    };
    let numbered = (2_u32..).map(|number| format!("{} {number}", cut(MAX_NAME_CHARS - 11)));
    let mut names = std::iter::once(cut(MAX_NAME_CHARS)).chain(numbered);
    let free = names.find(|name| !name.is_empty() && !taken.contains(name)).unwrap_or_default();
    taken.insert(free.clone());
    free
}
