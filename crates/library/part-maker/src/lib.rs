//! Makes a symbol and a footprint from what a data sheet lists (D46, A167). Nothing here performs I/O.

mod described;
mod footprint;
mod matching;
mod print;
mod symbol;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Footprint, LibraryRef, Symbol, check};

pub use described::{DescribedPad, DescribedPart, DescribedPin, PadForm, PinSide};

/// Both are called like the part. The symbol proposes the footprint, so that a component gets both.
///
/// A list that contradicts itself is refused, naming the pin or pad.
pub fn make(part: &DescribedPart) -> Result<(Symbol, Footprint), DocError> {
    matching::check(part)?;
    let source = LibraryRef::own(part.name.trim());
    let (symbol, footprint) = (symbol::of(part, &source), footprint::of(part, &source));
    check::symbol(&symbol).map_err(in_words_of_the_part)?;
    check::footprint(&footprint).map_err(in_words_of_the_part)?;
    Ok((symbol, footprint))
}

/// The lists of the description are those of the parts, only without what lies around and inside.
fn in_words_of_the_part(error: DocError) -> DocError {
    match error {
        DocError::InvalidArgs { field, reason } => {
            DocError::InvalidArgs { field: field.replace("units[0].", "").replace(".shape.", "."), reason }
        }
        other => other,
    }
}
