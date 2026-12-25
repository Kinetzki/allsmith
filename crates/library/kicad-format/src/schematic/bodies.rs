//! The second way to draw a symbol, such as a gate by the rules of De Morgan. Its pins can stand elsewhere.
//!
//! The reader of symbols takes the first body alone. For the few symbols that stand on a sheet with another one, the two
//! change their names before it reads them.

use std::ops::Range;

use crate::{KicadError, Source, reader::Reader};

/// The text of the symbol in which the body of this style is the first. Every line stays where it is.
pub(super) fn exchanged(source: Source<'_>, style: u32) -> Result<String, KicadError> {
    let mut text = String::with_capacity(source.text.len());
    let mut done = 0;
    for Name { place, unit, style } in names(source, style)? {
        text.push_str(&source.text[done..place.start]);
        text.push_str(&format!("{unit}_{style}"));
        done = place.end;
    }
    text.push_str(&source.text[done..]);
    Ok(text)
}

/// The name of a unit, such as `Gate_1_2`.
struct Name<'a> {
    place: Range<usize>,
    /// All of it up to the style.
    unit: &'a str,
    /// The style that it gets.
    style: u32,
}

/// Those of the units with one of the two bodies.
fn names(source: Source<'_>, style: u32) -> Result<Vec<Name<'_>>, KicadError> {
    let mut reader = Reader::new(source)?;
    let Some(mut symbol) = reader.root(&["symbol"])? else { return Ok(Vec::new()) };
    let mut names = Vec::new();
    while let Some(mut unit) = symbol.next_list()? {
        if unit.name() != "symbol" {
            continue;
        }
        let name = unit.word()?.raw();
        let Some((of_unit, own)) = name.rsplit_once('_') else { continue };
        let style = match own.parse() {
            Ok(1) => style,
            Ok(own) if own == style => 1,
            _ => continue,
        };
        // The text begins with the bracket of the symbol, so this is all of it up to the name.
        let read = symbol.text_so_far();
        let end = read.len() - usize::from(read.ends_with('"'));
        names.push(Name { place: end - name.len()..end, unit: of_unit, style });
    }
    Ok(names)
}
