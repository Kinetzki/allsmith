//! What somebody tells the simulator in a text, such as `.tran 1u 10m`.

use allsmith_model_reader::number;

use super::sources::Times;

/// Where a line begins with one of these, KiCad gives the whole text to its simulator.
const STATEMENTS: [&str; 38] = [
    ".ac", ".control", ".csparam", ".dc", ".disto", ".else", ".elseif", ".end", ".endc", ".endif", ".ends", ".four",
    ".func", ".global", ".ic", ".if", ".include", ".lib", ".meas", ".model", ".nodeset", ".noise", ".op", ".options",
    ".param", ".plot", ".print", ".probe", ".pz", ".save", ".sens", ".sp", ".subckt", ".temp", ".tf", ".title",
    ".tran", ".width",
];
/// Of a statement in the list of what is lost.
const MAX_SHOWN: usize = 60;

/// A calculation, as the simulator understands it.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    AtRest,
    OverTime {
        step: f64,
        end: f64,
        /// From here on it is recorded.
        start: f64,
        largest_step: Option<f64>,
        from_zero: bool,
    },
    OverFrequency {
        from: f64,
        to: f64,
        /// None when the points have the same distance from each other.
        points_per_decade: Option<f64>,
    },
    Sweep {
        /// The name of a source or of a part, or `TEMP`.
        of: String,
        from: f64,
        to: f64,
        step: f64,
        has_second: bool,
    },
}

impl Command {
    /// Of a calculation over time.
    pub fn times(&self) -> Option<Times> {
        match self {
            Self::OverTime { step, end, .. } => Some(Times { step: *step, duration: *end }),
            _ => None,
        }
    }
}

/// The commands in a text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Commands {
    /// Each with the words that it stands there with.
    pub known: Vec<(String, Command)>,
    /// What nobody here can do, in words for the list of such things.
    pub lost: Vec<String>,
}

impl Commands {
    /// Of a text on a page. None when it is meant for people.
    pub fn of_text(text: &str) -> Option<Self> {
        lines(text).any(is_statement).then(|| Self::read(text))
    }

    pub fn read(text: &str) -> Self {
        let mut found = Self::default();
        let mut ends_with = None;
        for statement in statements(text) {
            let words: Vec<&str> = statement.split_whitespace().collect();
            let Some((name, values)) = words.split_first() else { continue };
            let first = name.to_lowercase();
            if let Some(end) = ends_with {
                ends_with = Some(end).filter(|end| first != *end);
                continue;
            }
            let command = match first.as_str() {
                ".op" => Some(Command::AtRest),
                ".tran" => over_time(values),
                ".ac" => over_frequency(values),
                ".dc" => sweep(values),
                ".end" | ".title" => continue,
                _ => {
                    ends_with = match first.as_str() {
                        ".control" => Some(".endc"),
                        ".subckt" => Some(".ends"),
                        _ => None,
                    };
                    let is_coupled = is_coupling(&statement);
                    found.lost.push(if is_coupled { "coupled inductors".to_owned() } else { lost(name) });
                    continue;
                }
            };
            match command {
                Some(command) => found.known.push((statement, command)),
                None => found.lost.push(lost(&statement)),
            }
        }
        found
    }
}

/// How a command is called in the list of what is lost.
pub fn lost(statement: &str) -> String {
    let mut signs = statement.chars();
    let shown: String = signs.by_ref().take(MAX_SHOWN).collect();
    let more = if signs.next().is_some() { "…" } else { "" };
    format!("simulation commands `{shown}{more}`")
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\r', '\n']).map(str::trim)
}

fn is_statement(line: &str) -> bool {
    let first = line.split(' ').next().unwrap_or_default();
    STATEMENTS.iter().any(|statement| statement.eq_ignore_ascii_case(first)) || is_coupling(line)
}

/// `K1 L1 L2 0.98`
fn is_coupling(line: &str) -> bool {
    let mut words = line.split_whitespace();
    let mut begins =
        |letter: char| words.next().is_some_and(|word| word.starts_with([letter, letter.to_ascii_lowercase()]));
    begins('K') && begins('L') && begins('L') && words.next().is_some()
}

/// Without comments. A line with a `+` in front goes on with the one above.
fn statements(text: &str) -> Vec<String> {
    let mut statements: Vec<String> = Vec::new();
    for line in lines(text).filter(|line| !line.starts_with('*')) {
        let line = line.split(';').next().unwrap_or_default();
        match (line.strip_prefix('+'), statements.last_mut()) {
            (Some(more), Some(last)) => last.extend([" ", more]),
            _ => statements.push(line.to_owned()),
        }
    }
    statements
}

fn numbers<const COUNT: usize>(words: &[&str]) -> Option<[f64; COUNT]> {
    let numbers: Vec<f64> = words.iter().map(|word| number(word)).collect::<Option<_>>()?;
    numbers.try_into().ok()
}

/// `1u 10m 0 1u uic`
fn over_time(words: &[&str]) -> Option<Command> {
    let (words, from_zero) = match words.split_last() {
        Some((last, before)) if last.eq_ignore_ascii_case("uic") => (before, true),
        _ => (words, false),
    };
    let [step, end] = numbers(words.get(..2)?)?;
    let (start, largest_step) = match words[2..] {
        [] => (0.0, None),
        [start] => (number(start)?, None),
        [start, largest_step] => (number(start)?, Some(number(largest_step)?)),
        _ => return None,
    };
    let is_possible = step > 0.0 && start >= 0.0 && end > start && largest_step.is_none_or(|step| step > 0.0);
    is_possible.then_some(Command::OverTime { step, end, start, largest_step, from_zero })
}

/// `dec 10 1 100k`
fn over_frequency(words: &[&str]) -> Option<Command> {
    let (spacing, values) = words.split_first()?;
    let [count, from, to] = numbers(values)?;
    let points_per_decade = match spacing.to_lowercase().as_str() {
        "dec" => Some(count),
        "oct" => Some(count * 10f64.log2()),
        "lin" => None,
        _ => return None,
    };
    (count > 0.0 && from > 0.0 && to > from).then_some(Command::OverFrequency { from, to, points_per_decade })
}

/// `V1 0 5 0.1`
fn sweep(words: &[&str]) -> Option<Command> {
    let (of, values) = words.split_first()?;
    let [from, to, step] = numbers(values.get(..3)?)?;
    let has_second = values.len() > 3;
    Some(Command::Sweep { of: (*of).to_owned(), from, to, step, has_second })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(text: &str) -> Vec<Command> {
        let Commands { known, lost } = Commands::of_text(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(lost, [""; 0], "{text}");
        known.into_iter().map(|(_, command)| command).collect()
    }

    #[test]
    fn calculations_are_read_with_units_and_over_several_lines() {
        let over_time = Command::OverTime { step: 1e-6, end: 1e-2, start: 0.0, largest_step: None, from_zero: false };
        assert_eq!(commands(".tran 1u 10m"), std::slice::from_ref(&over_time));
        assert_eq!(commands("* a note\r\n.TRAN 1us\n+ 10ms ; until here"), [over_time]);
        let longer =
            Command::OverTime { step: 1e-6, end: 1e-2, start: 1e-3, largest_step: Some(5e-7), from_zero: true };
        assert_eq!(commands(".tran 1u 10m 1m 0.5u UIC"), [longer]);
        let over_frequency = |points_per_decade| Command::OverFrequency { from: 1.0, to: 1e8, points_per_decade };
        let read = commands(".ac dec 10 1 100Meg\n.ac lin 100 1 100Meg\n.op");
        assert_eq!(read, [over_frequency(Some(10.0)), over_frequency(None), Command::AtRest]);
        let sweep =
            |of: &str, has_second| Command::Sweep { of: of.to_owned(), from: 0.0, to: 5.0, step: 0.1, has_second };
        assert_eq!(commands(".dc V1 0 5 0.1\n.dc TEMP 0 5 100m V2 0 1 1"), [sweep("V1", false), sweep("TEMP", true)]);
    }

    #[test]
    fn a_text_for_people_is_none_for_the_simulator() {
        for text in ["", "Filter", ".option", "...and so on", ".transient", "K1 is the relay", "K1 L1 L2", "R1 a b 10k"]
        {
            assert_eq!(Commands::of_text(text), None, "{text}");
        }
    }

    #[test]
    fn what_cannot_be_done_is_named() {
        let lost = |text: &str| {
            let Commands { known, lost } = Commands::of_text(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(known, [], "{text}");
            lost.into_iter().map(|lost| lost.replace("simulation commands ", "")).collect::<Vec<_>>()
        };
        assert_eq!(lost(".OPTIONS reltol=1m\n.title Filter\n.end"), ["`.OPTIONS`"]);
        assert_eq!(lost(".control\nrun\n.tran 1u 1m\nplot v(out)\n.endc\n.ic v(out)=1"), ["`.control`", "`.ic`"]);
        assert_eq!(lost("K1 L1 L2 0.98"), ["coupled inductors"]);
        assert_eq!(lost(".temp 50\nR9 out 0 10k"), ["`.temp`", "`R9`"]);
        let refused = [
            ".tran 10m",
            ".tran {step} 10m",
            ".tran 1u 1m 2m",
            ".tran 0 1m",
            ".ac dec 10 0 1k",
            ".ac 10 1 1k",
            ".dc V1 0 5",
        ];
        for text in refused {
            assert_eq!(lost(text), [format!("`{text}`")]);
        }
        let long = format!(".tran {}", "x".repeat(100));
        assert_eq!(lost(&long), [format!("`{}…`", &long[..MAX_SHOWN])]);
    }
}
