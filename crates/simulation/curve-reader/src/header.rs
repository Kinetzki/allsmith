//! The lines in front of the numbers.

use crate::{ReadError, damaged};

const END: &[u8] = b"Binary:\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plot {
    AtRest,
    OverTime,
    OverFrequency,
}

pub struct Header<'a> {
    pub plot: Plot,
    pub points: usize,
    /// Their names. Unless the plot is one at rest, the first is time or frequency.
    pub variables: Vec<&'a str>,
}

impl<'a> Header<'a> {
    /// Also gives back what stands behind it.
    pub fn read(result: &'a [u8]) -> Result<(Self, &'a [u8]), ReadError> {
        let end = result.windows(END.len()).position(|bytes| bytes == END).ok_or(damaged("it is cut off"))?;
        let text = str::from_utf8(&result[..end]).map_err(|_| damaged("its header is no text"))?;
        let (facts, variables) = text.split_once("Variables:\n").ok_or(damaged("it names no variables"))?;
        // "No. Variables:" does not end its line there, so this is the line of its own.
        let fact = |name: &str| {
            let found = facts.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
            found.map(str::trim).ok_or(damaged("its header is not complete"))
        };
        let count = |name: &str| fact(name)?.parse::<usize>().map_err(|_| damaged("its header has no numbers"));
        let plot = match (fact("Plotname")?, fact("Flags")?) {
            ("Operating Point", "real") => Plot::AtRest,
            ("Transient Analysis", "real") => Plot::OverTime,
            ("AC Analysis", "complex") => Plot::OverFrequency,
            _ => return Err(damaged("it is of another kind")),
        };
        let names = variables.lines().map(|line| line.split_ascii_whitespace().nth(1));
        let variables: Vec<&str> = names.collect::<Option<_>>().ok_or(damaged("a variable has no name"))?;
        let first = match plot {
            Plot::AtRest => None,
            Plot::OverTime => Some("time"),
            Plot::OverFrequency => Some("frequency"),
        };
        let has_axis = first.is_none_or(|first| variables.first() == Some(&first));
        if variables.is_empty() || variables.len() != count("No. Variables")? || !has_axis {
            return Err(damaged("its variables are not those that it says"));
        }
        Ok((Self { plot, points: count("No. Points")?, variables }, &result[end + END.len()..]))
    }
}
