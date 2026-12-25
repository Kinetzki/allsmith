//! KiCad's names for several nets at once, read as `NET_SETTINGS::ParseBusVector` and `ParseBusGroup` do.

use std::ops::RangeInclusive;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Bus {
    /// `D[0..7]` for `D0` to `D7`. What stands behind the bracket stands behind every number.
    Vector { name: String, numbers: RangeInclusive<u32>, suffix: String },
    /// `USB{DP DM}`. Members can be buses themselves; a space within one is written with a backslash.
    Group { name: String, members: Vec<String> },
}

/// None when the text names a single net.
pub(crate) fn parse(text: &str) -> Option<Bus> {
    let letters: Vec<char> = text.chars().collect();
    vector(&letters).or_else(|| group(&letters))
}

/// Braces after one of these are mark-up and part of a name, as in `~{RESET}`.
fn is_markup(letters: &[char], brace: usize) -> bool {
    brace > 0 && matches!(letters[brace - 1], '_' | '^' | '~')
}

/// Letters of a name, without the quotes and backslashes that let it contain spaces.
struct Letters<'a> {
    all: &'a [char],
    at: usize,
    is_quoted: bool,
}

enum Letter {
    /// Part of the name, whatever it is.
    Plain(char),
    /// May have a meaning.
    Special(char),
}

impl<'a> Letters<'a> {
    fn new(all: &'a [char]) -> Self {
        Self { all, at: 0, is_quoted: false }
    }

    /// The next letter and where it stands.
    fn next(&mut self) -> Option<(usize, Letter)> {
        loop {
            let at = self.at;
            let letter = *self.all.get(at)?;
            self.at += 1;
            let next = self.all.get(at + 1).copied();
            match letter {
                '"' if !self.is_escaped(at) => self.is_quoted = !self.is_quoted,
                '\\' if next == Some(' ') || (self.is_quoted && next.is_some()) => {
                    self.at += 1;
                    return Some((at + 1, Letter::Plain(self.all[at + 1])));
                }
                _ if self.is_quoted => return Some((at, Letter::Plain(letter))),
                _ => return Some((at, Letter::Special(letter))),
            }
        }
    }

    fn is_escaped(&self, at: usize) -> bool {
        self.all[..at].iter().rev().take_while(|letter| **letter == '\\').count() % 2 == 1
    }
}

fn vector(all: &[char]) -> Option<Bus> {
    let mut letters = Letters::new(all);
    let mut name = String::new();
    let mut depth = 0_i32;
    let is_around_name = loop {
        match letters.next()? {
            (at, Letter::Special('{')) => {
                if !is_markup(all, at) {
                    return None;
                }
                depth += 1;
                name.push('{');
            }
            (_, Letter::Special('}')) => {
                depth -= 1;
                name.push('}');
            }
            (_, Letter::Special(' ' | ']')) => return None,
            (_, Letter::Special('[')) if depth > 0 && name.ends_with('{') => {
                // The mark-up is about the numbers alone, as in `D_{[1..2]}`.
                name.truncate(name.len() - 2);
                break false;
            }
            (_, Letter::Special('[')) => break depth > 0,
            (_, Letter::Plain(letter) | Letter::Special(letter)) => name.push(letter),
        }
    };
    let rest: String = all[letters.at..].iter().collect();
    let (first, rest) = rest.split_once("..")?;
    let (last, rest) = rest.split_once(']')?;
    let (first, last) = (number(first)?, number(last)?);
    let mut suffix = String::new();
    for letter in rest.chars() {
        match letter {
            '}' => {
                depth -= 1;
                if is_around_name {
                    suffix.push('}');
                }
            }
            '+' | '-' | 'P' | 'N' => suffix.push(letter),
            _ => return None,
        }
    }
    let numbers = first.min(last)..=first.max(last);
    (depth == 0 && first != last).then_some(Bus::Vector { name, numbers, suffix })
}

/// Nothing at all counts as 0.
fn number(digits: &str) -> Option<u32> {
    let is_number = digits.bytes().all(|byte| byte.is_ascii_digit());
    if digits.is_empty() { Some(0) } else { digits.parse().ok().filter(|_| is_number) }
}

fn group(all: &[char]) -> Option<Bus> {
    let mut letters = Letters::new(all);
    let mut name = String::new();
    let mut depth = 0_i32;
    loop {
        match letters.next()? {
            (at, Letter::Special('{')) => {
                if !is_markup(all, at) {
                    break;
                }
                depth += 1;
                name.push('{');
            }
            (_, Letter::Special('}')) => {
                depth -= 1;
                name.push('}');
            }
            (_, Letter::Special(' ' | '[' | ']')) => return None,
            (_, Letter::Plain(letter) | Letter::Special(letter)) => name.push(letter),
        }
    }
    if depth != 0 {
        return None;
    }
    let mut members = Vec::new();
    let mut member = String::new();
    loop {
        match letters.next()? {
            (at, Letter::Special('{')) => {
                if !is_markup(all, at) {
                    return None;
                }
                depth += 1;
                member.push('{');
            }
            (_, Letter::Special('}')) if depth > 0 => {
                depth -= 1;
                member.push('}');
            }
            (_, Letter::Special(end @ (' ' | ',' | '}'))) => {
                if !member.is_empty() {
                    members.push(std::mem::take(&mut member));
                }
                if end == '}' {
                    return Some(Bus::Group { name, members });
                }
            }
            (_, Letter::Plain(' ')) => member.push_str("\\ "),
            (_, Letter::Plain(letter) | Letter::Special(letter)) => member.push(letter),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vector_nets(text: &str) -> Vec<String> {
        match parse(text) {
            Some(Bus::Vector { name, numbers, suffix }) => {
                numbers.map(|number| format!("{name}{number}{suffix}")).collect()
            }
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn numbered_nets_come_in_rising_order() {
        let cases: [(&str, &[&str]); 9] = [
            ("D[0..2]", &["D0", "D1", "D2"]),
            ("D[2..0]", &["D0", "D1", "D2"]),
            ("[8..9]", &["8", "9"]),
            ("CLK[0..1]+", &["CLK0+", "CLK1+"]),
            ("TX[1..2]N", &["TX1N", "TX2N"]),
            ("I^{2}C[0..1]", &["I^{2}C0", "I^{2}C1"]),
            ("~{BE[0..1]}", &["~{BE0}", "~{BE1}"]),
            ("D_{[1..2]}", &["D1", "D2"]),
            ("\"MY BUS\"[0..1]", &["MY BUS0", "MY BUS1"]),
        ];
        for (text, nets) in cases {
            assert_eq!(vector_nets(text), nets, "{text}");
        }
        assert_eq!(vector_nets("MY\\ BUS[0..1]"), ["MY BUS0", "MY BUS1"]);
    }

    #[test]
    fn groups_keep_their_members_as_they_are_written() {
        let cases: [(&str, &str, &[&str]); 5] = [
            ("USB{DP DM}", "USB", &["DP", "DM"]),
            ("{A, B  C}", "", &["A", "B", "C"]),
            ("~{X}Y{A B}", "~{X}Y", &["A", "B"]),
            ("P{\"A B\" C}", "P", &["A\\ B", "C"]),
            ("E{}", "E", &[]),
        ];
        for (text, name, members) in cases {
            let members = members.iter().map(|member| (*member).to_owned()).collect();
            assert_eq!(parse(text), Some(Bus::Group { name: name.to_owned(), members }), "{text}");
        }
    }

    #[test]
    fn there_is_no_group_within_a_group() {
        assert_eq!(parse("MEM{D[0..7] ~{CAS} CK{P N}}"), None);
    }

    #[test]
    fn everything_else_is_a_single_net() {
        let texts = [
            "",
            "GND",
            "D[3..3]",
            "D[0..x]",
            "D[0..7",
            "D[0]",
            "D[0..7]x",
            "A B[0..1]",
            "~{RESET}",
            "USB{DP DM",
            "A]",
            "D[0..99999999999]",
            "D{[0..1]",
            "[",
            "{",
            "\"",
            "\\",
        ];
        for text in texts {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
