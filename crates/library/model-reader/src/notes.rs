//! Comments that stand at a model. They often are the only place that says which of its pins is which.

const MAX_LINES: usize = 40;
const MAX_CHARS: usize = 200;

const MARK: char = '*';

/// Those directly above the line `head` and those from there to `end`. Of too many the nearest ones, because above them
/// often stands a long licence.
pub fn around(lines: &[&str], head: usize, end: usize) -> Vec<String> {
    let below: Vec<&str> = lines[head..end].iter().filter_map(|line| said(line)).take(MAX_LINES).collect();
    let above = lines[..head].iter().rev().take_while(|line| line.starts_with(MARK)).filter_map(|line| said(line));
    let mut notes: Vec<&str> = above.take(MAX_LINES - below.len()).collect();
    notes.reverse();
    notes.extend(below);
    // Some draw lines down to the pins, so what stands below one another has to stay there.
    let blanks = |note: &&str| note.chars().take_while(|sign| sign.is_whitespace()).count();
    let margin = notes.iter().map(blanks).min().unwrap_or_default();
    let shown = |note: &str| {
        let signs = note.chars().skip(margin).take(MAX_CHARS);
        signs.map(|sign| if sign.is_control() { ' ' } else { sign }).collect()
    };
    notes.into_iter().map(shown).collect()
}

/// The text of a comment, if it is more than a frame.
fn said(line: &str) -> Option<&str> {
    let text = line.strip_prefix(MARK)?.trim_matches(MARK).trim_end();
    text.contains(char::is_alphanumeric).then_some(text)
}
