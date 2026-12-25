//! KiCad's mark-up: `~{RESET}` puts a bar over the text, `^{2}` raises it and `_{IN}` lowers it.

/// A piece of text that is written in one way. Its children come before its own text.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Run<'a> {
    pub text: &'a str,
    pub level: Level,
    pub overbar: bool,
    pub children: Vec<Run<'a>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum Level {
    #[default]
    Normal,
    Raised,
    Lowered,
}

impl Level {
    pub(crate) fn size(self) -> f64 {
        if self == Self::Normal { 1.0 } else { 0.8 }
    }

    /// Downwards, in heights of the smaller letters.
    pub(crate) fn offset(self) -> f64 {
        match self {
            Self::Normal => 0.0,
            Self::Raised => -0.35,
            Self::Lowered => 0.15,
        }
    }
}

/// How deep marks can lie inside each other. Text from files is not trusted to stay reasonable.
const MAX_DEPTH: usize = 16;

pub(crate) fn runs(text: &str) -> Vec<Run<'_>> {
    parse(text, Level::Normal, MAX_DEPTH)
}

fn parse(text: &str, level: Level, depth: usize) -> Vec<Run<'_>> {
    let mut runs = Vec::new();
    let mut rest = text;
    while let Some((before, mark, inside, after)) = next_mark(rest).filter(|_| depth > 0) {
        push_text(&mut runs, before, level);
        rest = after;
        if inside.is_empty() {
            continue;
        }
        let inner = match mark {
            '^' => Level::Raised,
            '_' => Level::Lowered,
            _ => level,
        };
        let children = parse(inside, inner, depth - 1);
        runs.push(Run { level: inner, overbar: mark == '~', children, ..Run::default() });
    }
    push_text(&mut runs, rest, level);
    runs
}

fn push_text<'a>(runs: &mut Vec<Run<'a>>, text: &'a str, level: Level) {
    if !text.is_empty() {
        runs.push(Run { text, level, ..Run::default() });
    }
}

/// The first complete mark: what stands before it, its sign, what is inside its braces, and what follows.
fn next_mark(text: &str) -> Option<(&str, char, &str, &str)> {
    let starts = text.match_indices(['~', '^', '_']);
    starts.filter(|(at, sign)| text[at + sign.len()..].starts_with('{')).find_map(|(at, sign)| {
        let inside = &text[at + sign.len() + 1..];
        let end = closing(inside)?;
        Some((&text[..at], sign.chars().next()?, &inside[..end], &inside[end + 1..]))
    })
}

fn closing(text: &str) -> Option<usize> {
    let mut open = 0;
    for (at, character) in text.char_indices() {
        match character {
            '{' => open += 1,
            '}' if open == 0 => return Some(at),
            '}' => open -= 1,
            _ => {}
        }
    }
    None
}
