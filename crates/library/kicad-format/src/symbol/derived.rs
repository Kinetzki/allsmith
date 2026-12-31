//! Symbols derived from others: they take over what they do not say themselves.

use std::{collections::HashMap, fmt::Display};

use allsmith_electronics_model::{
    Angle, Pin, Point, Presence, Shape, Symbol, SymbolDrawing, SymbolId, SymbolKind, SymbolText, SymbolUnit, TextPlace,
    check,
};

use super::{
    EDITOR,
    raw::{Field, Known, RawSymbol},
};
use crate::{
    KicadError, LibraryPart, Reading, SymbolSimulation, Symbols, effects::Effects, left_out::LeftOuts,
    reader::shortened, simulation::Fields, source_words,
};

/// How often a symbol can be derived from one that is derived itself. In KiCad's libraries it is once.
const MAX_GENERATIONS: usize = 20;
/// What the symbols of one library may take up, in bytes. Derived ones repeat everything of their original, so that a
/// small file could ask for any amount.
const MAX_MEMORY: usize = 500_000_000;
/// What KiCad calls a part whose library names no letters.
const USUAL_PREFIX: &str = "U";

type Read<'a> = Result<RawSymbol<'a>, KicadError>;

pub(super) struct Library<'s, 'a> {
    symbols: &'s [Read<'a>],
    by_name: HashMap<&'s str, &'s RawSymbol<'a>>,
    memory_left: usize,
}

impl<'s, 'a> Library<'s, 'a> {
    pub fn new(symbols: &'s [Read<'a>]) -> Self {
        let by_name = symbols.iter().flatten().map(|symbol| (symbol.name.as_str(), symbol)).collect();
        Self { symbols, by_name, memory_left: MAX_MEMORY }
    }

    pub fn complete(mut self) -> Symbols {
        self.symbols.iter().map(|symbol| self.completed(symbol.as_ref().map_err(KicadError::clone)?)).collect()
    }

    fn completed(&mut self, symbol: &'s RawSymbol<'a>) -> Result<Reading<LibraryPart<Symbol>>, KicadError> {
        let ancestry = self.ancestry(symbol)?;
        let original = *ancestry.last().unwrap_or(&symbol);
        let memory = memory_of(&original.units);
        self.memory_left = self
            .memory_left
            .checked_sub(memory)
            .ok_or_else(|| error(symbol, "the symbols of this library take up too much memory"))?;
        let words = ancestry.iter().map(|symbol| symbol.keywords.as_str()).find(|words| !words.is_empty());
        let (keywords, source) = source_words::split(words.unwrap_or_default());
        let part = Symbol { source, ..assembled(symbol, &ancestry, original) };
        check::symbol(&part).map_err(|reason| error(symbol, reason))?;
        let mut simulation = Fields::default();
        ancestry.iter().flat_map(|symbol| &symbol.simulation).for_each(|(name, text)| simulation.take(name, text));
        let simulation = SymbolSimulation(simulation);
        let item = LibraryPart { part, keywords: keywords.to_owned(), simulation, other_shapes: Vec::new() };
        let mut left_out = LeftOuts::default();
        ancestry.iter().for_each(|symbol| left_out.append(&symbol.left_out));
        Ok(Reading { item, left_out: left_out.into_list() })
    }

    /// The symbol, the one it is derived from, and so on up to the original.
    fn ancestry(&self, symbol: &'s RawSymbol<'a>) -> Result<Vec<&'s RawSymbol<'a>>, KicadError> {
        let mut ancestry = vec![symbol];
        let mut next = &symbol.parent;
        while let Some(parent) = next {
            if ancestry.len() > MAX_GENERATIONS {
                return Err(error(symbol, "it is derived in a circle, or over too many others"));
            }
            let parent = *self.by_name.get(parent.as_str()).ok_or_else(|| {
                error(symbol, format!("`{}`, which it is derived from, is missing or broken", shortened(parent)))
            })?;
            ancestry.push(parent);
            next = &parent.parent;
        }
        Ok(ancestry)
    }
}

fn error(symbol: &RawSymbol<'_>, reason: impl Display) -> KicadError {
    let reason = format!("symbol `{}`: {reason}", shortened(&symbol.name));
    KicadError::Unreadable { file: symbol.file.to_owned(), line: symbol.line, reason }
}

fn assembled(symbol: &RawSymbol<'_>, ancestry: &[&RawSymbol<'_>], original: &RawSymbol<'_>) -> Symbol {
    let text = |known: Known| nearest(ancestry, known).map_or("", |field| &field.text);
    let place = |known: Known| nearest(ancestry, known).map_or_else(usual_place, |field| field.place);
    let mark =
        |mark: fn(&RawSymbol<'_>) -> Option<bool>| ancestry.iter().find_map(|symbol| mark(symbol)).unwrap_or(true);
    let datasheet = Some(text(Known::Datasheet)).filter(|datasheet| *datasheet != "~");
    Symbol {
        id: SymbolId::new(),
        name: symbol.name.clone(),
        source: None,
        kind: if original.is_supply { SymbolKind::Supply } else { SymbolKind::Part },
        prefix: prefix(text(Known::Reference)).to_owned(),
        value: text(Known::Value).to_owned(),
        description: text(Known::Description).to_owned(),
        datasheet: datasheet.unwrap_or_default().to_owned(),
        footprint: text(Known::Footprint).parse().ok(),
        presence: Presence {
            on_board: mark(|symbol| symbol.on_board),
            in_bill: mark(|symbol| symbol.in_bill),
            in_placement: mark(|symbol| symbol.in_placement),
        },
        pin_labels: original.pin_labels,
        reference_text: place(Known::Reference),
        value_text: place(Known::Value),
        units: units(&original.units),
    }
}

/// The field of the youngest symbol that has a text in it. An empty one does not replace that of the original.
fn nearest<'s>(ancestry: &[&'s RawSymbol<'_>], known: Known) -> Option<&'s Field> {
    let fields = || ancestry.iter().filter_map(|symbol| symbol.field(known));
    fields().find(|field| !field.text.is_empty()).or_else(|| fields().next_back())
}

fn usual_place() -> TextPlace {
    Effects::default().placed(Point::ORIGIN, Angle::ZERO, EDITOR)
}

/// The letters of a reference, such as `R` in `R1` or `R?`.
pub(crate) fn prefix(reference: &str) -> &str {
    let letters = reference.trim_end_matches(|character: char| character == '?' || character.is_ascii_digit());
    if letters.is_empty() { USUAL_PREFIX } else { letters }
}

/// Every unit with what all have in common, which stands first.
fn units(raw: &[SymbolUnit]) -> Vec<SymbolUnit> {
    let Some((common, own)) = raw.split_first() else { return vec![SymbolUnit::default()] };
    if own.is_empty() {
        return vec![common.clone()];
    }
    let whole = |unit: &SymbolUnit| SymbolUnit {
        name: unit.name.clone(),
        pins: [common.pins.as_slice(), &unit.pins].concat(),
        drawings: [common.drawings.as_slice(), &unit.drawings].concat(),
        texts: [common.texts.as_slice(), &unit.texts].concat(),
    };
    own.iter().map(whole).collect()
}

/// What `units` makes of these will take up, about.
fn memory_of(raw: &[SymbolUnit]) -> usize {
    let Some((common, own)) = raw.split_first() else { return 0 };
    let own_memory: usize = own.iter().map(memory_of_unit).sum();
    memory_of_unit(common).saturating_mul(own.len().max(1)).saturating_add(own_memory)
}

fn memory_of_unit(unit: &SymbolUnit) -> usize {
    let pins = unit.pins.iter().map(|pin| size_of::<Pin>() + pin.name.len() + pin.number.len());
    let drawings = unit.drawings.iter().map(|drawing| size_of::<SymbolDrawing>() + memory_of_points(&drawing.shape));
    let texts = unit.texts.iter().map(|text| size_of::<SymbolText>() + text.text.len());
    size_of::<SymbolUnit>() + pins.chain(drawings).chain(texts).sum::<usize>()
}

fn memory_of_points(shape: &Shape) -> usize {
    match shape {
        Shape::Lines { points } | Shape::Polygon { points } => points.len() * size_of::<Point>(),
        _ => 0,
    }
}
