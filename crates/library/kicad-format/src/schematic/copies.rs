//! The copies that a schematic keeps of the symbols on it, so that it can be shown without their libraries.

use allsmith_electronics_model::{Shape, Symbol, SymbolDrawing};

use super::bodies;
use crate::{
    KicadError, LeftOut, Source,
    reader::{List, Reader},
    symbol,
};

/// What the reader of symbols lists and what is no loss here, because every placed symbol has fields of its own.
const NO_LOSSES: [&str; 5] = [
    "additional fields",
    "fields shown besides reference and value",
    "footprints without a library",
    "marks for simulation",
    "shown names of fields",
];

/// A copy as it stands in the file, and what only schematics have to know about it.
pub(super) struct CopyText<'a> {
    text: &'a str,
    line: u32,
    is_local_supply: bool,
    joints: Joints,
}

/// Which pins of a symbol are joined inside of it.
#[derive(Debug, Clone, Default)]
pub(super) struct Joints {
    /// All those that have the same number.
    pub by_number: bool,
    pub groups: Vec<Vec<String>>,
}

pub(super) struct Copy {
    /// Its source is what its keywords say about it. An error says what our model has against it.
    pub symbol: Result<Symbol, String>,
    /// The name of such a supply symbol holds on its sheet alone.
    pub is_local_supply: bool,
    pub joints: Joints,
}

impl<'a> CopyText<'a> {
    /// The name of the copy, and where it stands.
    pub fn read(list: &mut List<'_, 'a>) -> Result<(String, Self), KicadError> {
        let line = list.line();
        let name = list.text()?.into_owned();
        let mut is_local_supply = false;
        let mut joints = Joints::default();
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "power" => is_local_supply = item.next_word()?.is_some_and(|word| word.is("local")),
                "duplicate_pin_numbers_are_jumpers" => joints.by_number = item.yes()?,
                "jumper_pin_groups" => joints.groups = read_groups(&mut item)?,
                _ => {}
            }
        }
        Ok((name, Self { text: list.text_so_far(), line, is_local_supply, joints }))
    }

    /// The symbol with the body of this style, and what was left out of it.
    pub fn complete(&self, file: &str, style: u32, format: u32) -> Result<(Copy, Vec<LeftOut>), KicadError> {
        let exchanged = if style > 1 { Some(bodies::exchanged(self.source(file), style)?) } else { None };
        let source = Source { text: exchanged.as_deref().unwrap_or(self.text), ..self.source(file) };
        let read = || -> Result<_, KicadError> {
            let mut reader = Reader::new(source)?;
            let list = reader.root(&["symbol"])?;
            list.map_or(Ok(None), |mut list| Ok(symbol::read_copy(&mut list, format)?.pop()))
        };
        let read = read().map_err(|error| self.moved(error))?;
        let (symbol, left_out) = match read {
            Some(Ok(reading)) => (Ok(reading.item.part), reading.left_out),
            Some(Err(KicadError::Unreadable { reason, .. })) => (Err(reason), Vec::new()),
            Some(Err(error)) => return Err(error),
            None => (Err("it is empty".to_owned()), Vec::new()),
        };
        let left_out = left_out.into_iter().filter(|loss| !NO_LOSSES.contains(&loss.what.as_str()));
        let left_out = left_out.map(|loss| LeftOut { line: self.line_in_file(loss.line), ..loss }).collect();
        Ok((Copy { symbol, is_local_supply: self.is_local_supply, joints: self.joints.clone() }, left_out))
    }

    fn source<'s>(&'s self, file: &'s str) -> Source<'s> {
        Source { file, text: self.text }
    }

    fn line_in_file(&self, line: u32) -> u32 {
        self.line + line - 1
    }

    fn moved(&self, error: KicadError) -> KicadError {
        match error {
            KicadError::Unreadable { file, line, reason } => {
                KicadError::Unreadable { file, line: self.line_in_file(line), reason }
            }
            other => other,
        }
    }
}

/// `(jumper_pin_groups ("1" "2") ("3" "4"))`
fn read_groups(list: &mut List<'_, '_>) -> Result<Vec<Vec<String>>, KicadError> {
    let mut groups = Vec::new();
    while let Some(mut item) = list.next_list()? {
        let mut group = Vec::new();
        while let Some(word) = item.next_word()? {
            group.push(word.text().into_owned());
        }
        groups.push(group);
    }
    Ok(groups)
}

/// How much a symbol takes up, counted in its pins, texts and corners.
pub(super) fn pieces(symbol: &Symbol) -> usize {
    let corners = |drawing: &SymbolDrawing| match &drawing.shape {
        Shape::Lines { points } | Shape::Polygon { points } => points.len(),
        _ => 1,
    };
    let units = symbol.units.iter();
    units.map(|unit| 1 + unit.pins.len() + unit.texts.len() + unit.drawings.iter().map(corners).sum::<usize>()).sum()
}
