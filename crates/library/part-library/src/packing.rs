//! Makes the packed library out of KiCad's folders. Only the tool `pack-library` needs this.

mod folders;
mod footprints;
mod symbols;

use std::{collections::BTreeSet, path::Path};

use allsmith_kicad_format::KicadError;
use thiserror::Error;

use crate::packed::{NewLibrary, write};

/// A packed library and what is in it.
#[derive(Debug)]
pub struct Packing {
    pub file: Vec<u8>,
    pub libraries: usize,
    pub symbols: usize,
    pub footprints: usize,
}

/// Everything that keeps the libraries from being packed, line by line.
#[derive(Debug, Error)]
#[error("{}", .0.join("\n"))]
pub struct Problems(Vec<String>);

/// The folder `symbols` holds each library as a file `.kicad_sym`, or as a folder `.kicad_symdir` with a file for each
/// symbol, and beside them files `.sp` with simulation models. The folder `footprints` holds folders `.pretty`. Every
/// single part is read, also in the form in which it lies in the packed library. The same input always makes the same
/// file.
pub fn pack(symbols: &Path, footprints: &Path) -> Result<Packing, Problems> {
    let model_files = symbols::model_files(symbols)?;
    let (symbols, footprints) = match (symbols::libraries(symbols), footprints::libraries(footprints)) {
        (Ok(symbols), Ok(footprints)) => (symbols, footprints),
        (Err(Problems(some)), Err(Problems(others))) => return Err(Problems([some, others].concat())),
        (Err(problems), _) | (_, Err(problems)) => return Err(problems),
    };
    let count = |libraries: &[NewLibrary]| libraries.iter().map(|library| library.items.len()).sum();
    Ok(Packing {
        libraries: symbols.len() + footprints.len(),
        symbols: count(&symbols),
        footprints: count(&footprints),
        file: write(symbols, footprints, model_files).map_err(Problems::one)?,
    })
}

impl Problems {
    fn one(problem: impl ToString) -> Self {
        Self(vec![problem.to_string()])
    }
}

impl From<KicadError> for Problems {
    fn from(error: KicadError) -> Self {
        Self::one(error)
    }
}

/// All values, or all that is wrong.
fn all<T>(results: impl IntoIterator<Item = Result<T, impl Into<Problems>>>) -> Result<Vec<T>, Problems> {
    let mut values = Vec::new();
    let mut problems = Vec::new();
    for result in results {
        match result {
            Ok(value) => values.push(value),
            Err(more) => problems.extend(more.into().0),
        }
    }
    if problems.is_empty() { Ok(values) } else { Err(Problems(problems)) }
}

/// Different numbers of pins or pads. Several pads can lead to one pin, and some have no number.
pub(crate) fn count_numbers<'a>(numbers: impl Iterator<Item = &'a String>) -> u32 {
    let different: BTreeSet<&String> = numbers.filter(|number| !number.is_empty()).collect();
    u32::try_from(different.len()).unwrap_or(u32::MAX)
}
