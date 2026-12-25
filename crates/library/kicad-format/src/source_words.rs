//! From which library a part was copied, for both directions. A project of KiCad has its parts in a library of its own,
//! and the words that help to find a part are the only place there where this can stand.

use allsmith_electronics_model::LibraryRef;

const COPIED_FROM: &str = "copied from ";

/// The words with the library behind them.
pub(crate) fn with_source(keywords: &str, source: &LibraryRef) -> String {
    let blank = if keywords.is_empty() { "" } else { " " };
    format!("{keywords}{blank}{COPIED_FROM}{source}")
}

/// Takes the library from the end of the words. What only looks similar stays with them.
pub(crate) fn split(words: &str) -> (&str, Option<LibraryRef>) {
    let found = words.rfind(COPIED_FROM).filter(|at| *at == 0 || words[..*at].ends_with(' '));
    let source = found.and_then(|at| Some((at, words[at + COPIED_FROM.len()..].parse().ok()?)));
    match source {
        Some((at, source)) => (words[..at].strip_suffix(' ').unwrap_or(&words[..at]), Some(source)),
        None => (words, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_kicad_05_the_library_of_a_part_stands_behind_its_words() {
        let source = LibraryRef::new("Device", "R small");
        for keywords in ["", "resistor", "resistor copied from hand", "copied from A:B", " two  blanks "] {
            assert_eq!(split(&with_source(keywords, &source)), (keywords, Some(source.clone())), "{keywords}");
        }
    }

    #[test]
    fn words_that_name_no_library_stay_words() {
        for words in
            ["", "resistor", "copied from hand", "copied from :R", "recopied from Device:R", "copied from Device:"]
        {
            assert_eq!(split(words), (words, None), "{words}");
        }
    }
}
