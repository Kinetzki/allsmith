//! Names of nets with placeholders, as `EDA_COMBINED_MATCHER` reads them for net classes.

use regex::{RegexBuilder, RegexSet, RegexSetBuilder};
use serde::Deserialize;

use crate::{
    buses::{self, Bus},
    escapes,
};

/// KiCad's demo projects have up to 72.
const MAX_PATTERNS: usize = 10_000;
/// Of one pattern when it is compiled, and of all together.
const MAX_BYTES: usize = 100_000;
const MAX_TOTAL_BYTES: usize = 50_000_000;

#[derive(Deserialize)]
pub struct PatternEntry {
    pub pattern: String,
    pub netclass: String,
}

/// KiCad reads each pattern in two ways, as a regular expression and as a name with `*` and `?`, and takes the nets
/// that either of them finds.
#[derive(Default)]
pub struct Patterns {
    expressions: RegexSet,
    /// The class that each expression stands for.
    classes: Vec<String>,
}

impl Patterns {
    pub fn new(entries: Vec<PatternEntry>) -> Result<Self, String> {
        let mut single = Vec::new();
        for PatternEntry { pattern, netclass } in &entries {
            expand(&escapes::plain(pattern), netclass, &mut single)?;
        }
        let (mut expressions, mut classes) = (Vec::new(), Vec::new());
        for (pattern, class) in single {
            for expression in [as_expression(&pattern), as_name(&pattern)] {
                if RegexBuilder::new(&expression).size_limit(MAX_BYTES).build().is_ok() {
                    // KiCad wants a find that begins with the name of the net, but not one that ends with it.
                    expressions.push(format!(r"\A(?:{expression})"));
                    classes.push(class.to_owned());
                }
            }
        }
        let expressions = RegexSetBuilder::new(&expressions).size_limit(MAX_TOTAL_BYTES).build();
        Ok(Self { expressions: expressions.map_err(|error| error.to_string())?, classes })
    }

    pub fn classes_of(&self, net: &str) -> impl Iterator<Item = &str> {
        self.expressions.matches(net).into_iter().map(|index| self.classes[index].as_str())
    }
}

/// The name of a bus stands for all nets in it.
fn expand<'c>(pattern: &str, class: &'c str, single: &mut Vec<(String, &'c str)>) -> Result<(), String> {
    let mut add = |pattern: String| {
        if single.len() == MAX_PATTERNS {
            return Err(format!("there are more than {MAX_PATTERNS}"));
        }
        single.push((pattern, class));
        Ok(())
    };
    match buses::parse(pattern) {
        None => add(pattern.to_owned()),
        Some(Bus::Vector { name, mut numbers, suffix }) => {
            numbers.try_for_each(|number| add(format!("{name}{number}{suffix}")))
        }
        Some(Bus::Group { members, .. }) => members.iter().try_for_each(|member| expand(member, class, single)),
    }
}

fn as_expression(pattern: &str) -> String {
    let start = if pattern.starts_with('^') { "" } else { "^" };
    let end = if pattern.ends_with('$') { "" } else { "$" };
    format!("{start}{pattern}{end}")
}

fn as_name(pattern: &str) -> String {
    let mut expression = String::from("^");
    for letter in pattern.chars() {
        match letter {
            '?' => expression.push('.'),
            '*' => expression.push_str(".*"),
            _ => expression.push_str(&regex::escape(letter.encode_utf8(&mut [0; 4]))),
        }
    }
    expression.push('$');
    expression
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classes(patterns: &[&str], net: &str) -> Vec<String> {
        let entry = |pattern: &&str| PatternEntry { pattern: (*pattern).to_owned(), netclass: (*pattern).to_owned() };
        let patterns = Patterns::new(patterns.iter().map(entry).collect()).unwrap();
        patterns.classes_of(net).map(str::to_owned).collect()
    }

    /// The patterns are those of KiCad's demo projects.
    #[test]
    fn t_kicad_12_patterns_find_the_same_nets_as_in_kicad() {
        let cases: [(&str, &[&str], &[&str]); 9] = [
            ("GND", &["GND"], &["GNDA", "/GND", "gnd"]),
            ("*clk", &["clk", "/main/clk"], &["clk0"]),
            (r"in\d+", &["in0", "in17"], &["in", "min3", "in1x"]),
            (r".*out\d+", &["/out3", "uout12"], &["/out"]),
            ("+?V?", &["+3V3", "+1V8"], &["+12V", "+5V"]),
            ("~?ctrl_*", &["~{ctrl_a}", "ctrl_"], &["ctrl_a"]),
            ("*DDR4-PS.?ASN*", &["/ddr/DDR4-PS.RASN", "DDR4-PS.CASN1"], &["DDR4-PS_RASN"]),
            ("D[0..2]", &["D0", "D2"], &["D3", "D[0..2]"]),
            ("USB{DP D[0..1]}", &["DP", "D1"], &["USB.DP", "USB"]),
        ];
        for (pattern, found, others) in cases {
            for net in found {
                assert_eq!(
                    classes(&[pattern], net).first().map(String::as_str),
                    Some(pattern),
                    "{pattern} finds {net}"
                );
            }
            for net in others {
                assert_eq!(classes(&[pattern], net), [""; 0], "{pattern} does not find {net}");
            }
        }
    }

    #[test]
    fn strange_patterns_find_nothing_and_do_no_harm() {
        for pattern in ["(", "a)|(b", "[z-a]", "(?:x{1000}){1000}", "", "\\"] {
            assert_eq!(classes(&[pattern], "b"), [""; 0], "{pattern}");
        }
        let wide = PatternEntry { pattern: "D[0..999999]".to_owned(), netclass: "HV".to_owned() };
        assert_eq!(Patterns::new(vec![wide]).err().as_deref(), Some("there are more than 10000"));
    }
}
