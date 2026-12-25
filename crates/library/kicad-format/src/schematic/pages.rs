//! The order and the names of the pages.

use std::{cmp::Ordering, collections::BTreeSet};

use allsmith_electronics_model::limits::MAX_NAME_CHARS;

use super::tree::Sheet;

/// Of a page whose sheet has none.
const USUAL_NAME: &str = "Page";
/// For the number behind a name that is taken.
const RESERVED_CHARS: usize = 10;

/// The sheets in the order of their page numbers. Where those are the same, the order of the tree stays.
pub(super) fn order(sheets: &[Sheet<'_>]) -> Vec<usize> {
    let number = |index: &usize| page_number(sheets, *index);
    let mut order: Vec<usize> = (0..sheets.len()).collect();
    order.sort_by(|a, b| compare(number(a), number(b)));
    order
}

fn page_number<'a>(sheets: &[Sheet<'a>], index: usize) -> &'a str {
    let Some(sheet) = sheets.get(index) else { return "" };
    let above = sheet.parent.and_then(|parent| sheets.get(parent));
    let number = match (sheet.symbol, above) {
        (Some(symbol), Some(above)) => {
            symbol.numbers.iter().find(|(path, _)| *path == above.path).map(|(_, number)| number)
        }
        _ => sheet.file.page_number.as_ref(),
    };
    number.map_or("", String::as_str)
}

/// As `SCH_SHEET::ComparePageNum`: numbers by their value, then everything else.
fn compare(a: &str, b: &str) -> Ordering {
    match (a.parse::<i64>(), b.parse::<i64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => pieces(a).cmp(&pieces(b)),
    }
}

/// The text cut where digits begin and end, so that `A2` comes before `A10`.
fn pieces(text: &str) -> Vec<(bool, u128, &str)> {
    let is_digit = |letter: &char| letter.is_ascii_digit();
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let end = rest.find(|letter: char| is_digit(&letter) != is_digit(&first)).unwrap_or(rest.len());
        let (piece, after) = rest.split_at(end);
        pieces.push(if is_digit(&first) { (false, piece.parse().unwrap_or(u128::MAX), "") } else { (true, 0, piece) });
        rest = after;
    }
    pieces
}

/// For each sheet. In the order of the pages, the first one with a name keeps it and the others get a number. Only
/// pages that we wrote can share one, because they did so before.
pub(super) fn names(sheets: &[Sheet<'_>], order: &[usize]) -> Vec<String> {
    let mut names = vec![String::new(); sheets.len()];
    let mut taken = BTreeSet::new();
    for index in order {
        let Some(sheet) = sheets.get(*index) else { continue };
        let path = if sheet.names.is_empty() { &sheet.name } else { &sheet.names.join("/") };
        let name = allowed(path, MAX_NAME_CHARS);
        if sheet.file.is_ours {
            taken.insert(name.clone());
            names[*index] = name;
            continue;
        }
        let shorter = allowed(path, MAX_NAME_CHARS - RESERVED_CHARS);
        let numbered = (2..).map(|number: u32| format!("{shorter}_{number}"));
        let mut free = std::iter::once(name.clone()).chain(numbered).filter(|name| !taken.contains(name));
        let name = free.next().unwrap_or(name);
        taken.insert(name.clone());
        names[*index] = name;
    }
    names
}

/// Of a name with more than `most` letters the end stays, which says the most about a sheet within others.
fn allowed(name: &str, most: usize) -> String {
    let letters: Vec<char> = name.chars().filter(|letter| !letter.is_control()).collect();
    let shown: String = match letters.len().checked_sub(most) {
        Some(over) if over > 0 => std::iter::once('…').chain(letters[over + 1..].iter().copied()).collect(),
        _ => letters.into_iter().collect(),
    };
    if shown.trim().is_empty() { USUAL_NAME.to_owned() } else { shown }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_ordered_as_in_kicad() {
        let ordered = ["1", "2", "10", "", "A", "A2", "A10", "B"];
        for (index, a) in ordered.iter().enumerate() {
            for b in &ordered[index + 1..] {
                assert_eq!(compare(a, b), Ordering::Less, "{a:?} before {b:?}");
                assert_eq!(compare(b, a), Ordering::Greater, "{b:?} after {a:?}");
            }
        }
    }

    #[test]
    fn names_of_pages_fit_into_the_model() {
        assert_eq!(allowed("Power/Regulator", MAX_NAME_CHARS), "Power/Regulator");
        assert_eq!(allowed(" \n", MAX_NAME_CHARS), "Page");
        assert_eq!(allowed(&"x".repeat(MAX_NAME_CHARS), MAX_NAME_CHARS), "x".repeat(MAX_NAME_CHARS));
        let long = allowed(&format!("{}/Regulator", "x".repeat(300)), MAX_NAME_CHARS);
        assert_eq!(long.chars().count(), MAX_NAME_CHARS);
        assert!(long.starts_with('…') && long.ends_with("/Regulator"));
    }
}
