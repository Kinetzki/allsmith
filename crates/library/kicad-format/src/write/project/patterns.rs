//! Which nets belong to a class. KiCad only takes patterns for that, so every net gets one that finds nothing else.

use std::collections::BTreeSet;

use allsmith_electronics_model::{NamedClass, NetName};

use crate::{
    settings::classes::patterns::{PatternEntry, Patterns},
    write::nets::NetNames,
};

/// For every net the name of its class and its pattern. Only the first class that lists a net has it.
pub(super) fn of<'c>(classes: &'c [NamedClass], names: &NetNames) -> Vec<(&'c str, String)> {
    let mut claimed = BTreeSet::new();
    let pairs = classes.iter().flat_map(|named| named.nets.iter().map(|net| (&*named.name, net)));
    let pairs: Vec<(&str, &NetName)> = pairs.filter(|(_, net)| claimed.insert(*net)).collect();
    let shown: Vec<&str> = pairs.iter().map(|(_, net)| names.shown(net)).collect();
    let ambiguous = ambiguous(&shown);
    let pattern = |name: &str| if ambiguous.contains(name) { expression(name) } else { name.to_owned() };
    pairs.iter().zip(&shown).map(|((class, _), name)| (*class, pattern(name))).collect()
}

/// The names that would find other nets, too, or that KiCad has in another form.
fn ambiguous<'n>(names: &[&'n str]) -> BTreeSet<&'n str> {
    let has_meaning = |name: &&&str| name.contains(['*', '?', '/']);
    let mut ambiguous: BTreeSet<&str> = names.iter().filter(has_meaning).copied().collect();
    let entry = |name: &&str| PatternEntry { pattern: (*name).to_owned(), netclass: (*name).to_owned() };
    let plain = names.iter().filter(|name| !has_meaning(name));
    // Too many of them for the reader are too many to compare.
    let Ok(patterns) = Patterns::new(plain.map(entry).collect()) else { return names.iter().copied().collect() };
    let known: BTreeSet<&str> = names.iter().copied().collect();
    for name in names {
        let others = patterns.classes_of(name).filter(|found| found != name);
        ambiguous.extend(others.filter_map(|found| known.get(found)).copied());
    }
    ambiguous
}

/// A regular expression that only finds this name. KiCad looks at braces first, so none stands in it, and has another
/// spelling for a `/` in the names of nets.
fn expression(name: &str) -> String {
    let mut expression = String::new();
    for letter in name.chars() {
        match letter {
            '/' => expression.push_str(r"(\x7bslash\x7d|/)"),
            '_' | '-' => expression.push(letter),
            _ if letter.is_ascii() && !letter.is_ascii_alphanumeric() => {
                expression.push_str(&format!(r"\x{:02x}", u32::from(letter)));
            }
            _ => expression.push(letter),
        }
    }
    expression
}

#[cfg(test)]
mod tests {
    use allsmith_electronics_model::NetClass;

    use super::*;

    #[test]
    fn t_kicad_05_a_class_keeps_its_nets_and_gets_no_others() {
        let names = ["GND", "+3V3", "A.B", "AxB", "I/O", "~{CS}", "D*", "DAT", "Net-(R1-Pad1)", "a b", "x?", "東京"];
        let nets = names.map(NetName::new);
        let class = |name: &str, nets: &[NetName]| NamedClass {
            name: name.to_owned(),
            class: NetClass::default(),
            nets: nets.to_vec(),
        };
        let classes: Vec<NamedClass> = nets.iter().map(|net| class(net.as_str(), std::slice::from_ref(net))).collect();
        let entries = of(&classes, &NetNames::new(&nets));
        let unchanged = ["GND", "+3V3", "AxB", "~{CS}", "DAT", "Net-(R1-Pad1)", "a b", "東京"];
        for (class, pattern) in &entries {
            assert_eq!(unchanged.contains(class), class == pattern, "{class}: {pattern}");
        }
        let entry = |(class, pattern): (&str, String)| PatternEntry { pattern, netclass: class.to_owned() };
        let patterns = Patterns::new(entries.into_iter().map(entry).collect()).unwrap();
        for name in names {
            assert_eq!(patterns.classes_of(name).collect::<BTreeSet<_>>(), BTreeSet::from([name]));
        }

        let twice = [class("first", &nets[..1]), class("second", &nets[..2])];
        let expected = [("first", "GND".to_owned()), ("second", "+3V3".to_owned())];
        assert_eq!(of(&twice, &NetNames::new(&nets)), expected);
    }
}
