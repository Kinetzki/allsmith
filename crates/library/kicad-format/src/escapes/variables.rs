//! Variables in texts, such as `${VALUE}`, and formulas, such as `@{1 + 1}`. A backslash in front makes one of them
//! nothing but text.

/// They begin with one of these and a brace.
const STARTS: [u8; 2] = *b"$@";
pub(crate) const GUARD: char = '\\';

/// A part of a text as KiCad understands it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stretch<'a> {
    /// Can hold variables.
    Open(&'a str),
    /// Would be a variable without the backslash that stands in front of it.
    Literal(&'a str),
}

pub(crate) fn stretches(text: &str) -> Vec<Stretch<'_>> {
    let mut stretches = Vec::new();
    let (mut begin, mut at) = (0, 0);
    while let Some((start, end)) = next(text, at) {
        if text[begin..start].ends_with(GUARD) {
            let before = start - GUARD.len_utf8();
            stretches.extend([Stretch::Open(&text[begin..before]), Stretch::Literal(&text[start..end])]);
            begin = end;
        }
        at = end;
    }
    stretches.push(Stretch::Open(&text[begin..]));
    stretches
}

/// Whether KiCad would look for something to put into the text.
pub(crate) fn has_variables(text: &str) -> bool {
    let is_one = |stretch: &Stretch<'_>| matches!(stretch, Stretch::Open(text) if next(text, 0).is_some());
    stretches(text).iter().any(is_one)
}

/// The text without the backslashes that KiCad does not show.
pub(crate) fn unguarded(text: &str) -> String {
    let shown = |stretch: Stretch<'_>| match stretch {
        Stretch::Open(text) | Stretch::Literal(text) => text.to_owned(),
    };
    stretches(text).into_iter().map(shown).collect()
}

/// The text with a backslash in front of everything that KiCad would put something else in for, except for `known`
/// variables. Those lose one that stands there already.
pub(super) fn guarded(text: &str, known: &[&str]) -> String {
    let mut guarded = String::with_capacity(text.len());
    let mut at = 0;
    while let Some((start, end)) = next(text, at) {
        guarded.push_str(&text[at..start]);
        if known.contains(&&text[start..end]) {
            guarded.truncate(guarded.trim_end_matches(GUARD).len());
        } else {
            guarded.push(GUARD);
        }
        guarded.push_str(&text[start..end]);
        at = end;
    }
    guarded + &text[at..]
}

/// Whether a backslash stands in front of one of the `known` variables. In KiCad it would be nothing but text there.
pub(crate) fn has_guarded(text: &str, known: &[&str]) -> bool {
    stretches(text).iter().any(|stretch| matches!(stretch, Stretch::Literal(literal) if known.contains(literal)))
}

/// Where the next one begins and ends. It goes on to the brace that closes it, or to the end of the text.
fn next(text: &str, from: usize) -> Option<(usize, usize)> {
    let is_start = |pair: &[u8]| STARTS.contains(&pair[0]) && pair[1] == b'{';
    let start = from + text.as_bytes()[from..].windows(2).position(is_start)?;
    let mut depth = 0;
    for (at, character) in text[start..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' if depth == 1 => return Some((start, start + at + 1)),
            '}' => depth -= 1,
            _ => {}
        }
    }
    Some((start, text.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backslash_takes_the_meaning_from_a_variable() {
        let cases = [
            ("plain", vec![Stretch::Open("plain")]),
            ("a ${B} c", vec![Stretch::Open("a ${B} c")]),
            ("a \\${B} c", vec![Stretch::Open("a "), Stretch::Literal("${B}"), Stretch::Open(" c")]),
            ("\\@{1 + ${B}} ${C}", vec![Stretch::Open(""), Stretch::Literal("@{1 + ${B}}"), Stretch::Open(" ${C}")]),
            ("\\${open", vec![Stretch::Open(""), Stretch::Literal("${open"), Stretch::Open("")]),
        ];
        for (text, expected) in cases {
            assert_eq!(stretches(text), expected, "{text}");
        }
    }
}
