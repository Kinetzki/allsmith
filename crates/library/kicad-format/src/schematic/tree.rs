//! Which sheets a schematic has. A file that is used three times stands for three of them.

use std::{cmp::Reverse, collections::BTreeMap};

use allsmith_electronics_model::{Presence, limits::MAX_PAGES};

use super::{
    beside,
    file::SheetFile,
    losses::Losses,
    placed::{PlacedSymbol, REFERENCE},
    sheet::SheetSymbol,
    variables::{Expanded, Expander},
};
use crate::{
    KicadError,
    settings::{Settings, TopSheet},
};

/// What all sheets together may hold: symbols with their pins and fields, wires, names and texts. Files that use each
/// other can come to any number.
const MAX_THINGS: usize = 2_000_000;
pub(super) const UNKNOWN_VARIABLES: &str = "text variables";

pub(super) struct Sheet<'a> {
    pub file: &'a SheetFile,
    /// None for a top-level sheet.
    pub symbol: Option<&'a SheetSymbol>,
    pub parent: Option<usize>,
    /// For each sheet symbol in the file. None when the file of that sheet is missing.
    pub children: Vec<Option<usize>>,
    /// The ids of the sheets from the top-level one on, by which symbols find their references.
    pub path: String,
    /// The same without the top-level sheet, as boards have it.
    pub path_on_board: String,
    pub name: String,
    /// The names of the sheets below the top-level one. Where there are several of those, its own comes first.
    pub names: Vec<String>,
    /// Whether a variable in its own name has no value.
    is_name_open: bool,
    /// What the marks of all sheets on the way here leave to the symbols.
    pub presence: Presence,
    pub is_fitted: bool,
    pub is_simulated: bool,
    /// The path of the file from the folder of the project.
    key: &'a str,
}

/// In the order of the tree: every sheet comes before those in it.
pub(super) struct Tree<'a> {
    pub sheets: Vec<Sheet<'a>>,
    settings: &'a Settings,
    expander: Expander,
    things: usize,
}

/// A sheet that still has to be looked into.
struct Waiting<'a> {
    file: &'a SheetFile,
    key: &'a str,
    name: &'a str,
    /// The sheet it is in, and which of the sheet symbols there stands for it.
    within: Option<(usize, usize)>,
}

impl<'a> Tree<'a> {
    pub fn new(
        tops: &'a [TopSheet],
        files: &'a BTreeMap<String, SheetFile>,
        settings: &'a Settings,
    ) -> Result<Self, KicadError> {
        let mut tree = Self { sheets: Vec::new(), settings, expander: Expander::default(), things: 0 };
        let tops = tops.iter().filter_map(|top| Some((top, files.get_key_value(&top.file)?)));
        let mut waiting: Vec<_> =
            tops.map(|(top, (key, file))| Waiting { file, key, name: &top.name, within: None }).collect();
        if waiting.len() > MAX_PAGES {
            let reason = format!("the project has more than {MAX_PAGES} sheets");
            return Err(KicadError::Unreadable { file: waiting[0].key.to_owned(), line: 1, reason });
        }
        let has_several = waiting.len() > 1;
        waiting.reverse();
        while let Some(next) = waiting.pop() {
            let index = tree.sheets.len();
            tree.add(&next, has_several)?;
            tree.look_into(index, files, &mut waiting)?;
        }
        Ok(tree)
    }

    fn add(&mut self, new: &Waiting<'a>, has_several_tops: bool) -> Result<(), KicadError> {
        let index = self.sheets.len();
        let mut sheet = Sheet {
            file: new.file,
            symbol: None,
            parent: None,
            children: vec![None; new.file.sheets.len()],
            path: format!("/{}", new.file.id),
            path_on_board: String::new(),
            name: String::new(),
            names: Vec::new(),
            is_name_open: false,
            presence: Presence::default(),
            is_fitted: true,
            is_simulated: true,
            key: new.key,
        };
        if let Some((parent, place)) = new.within
            && let Some(above) = self.sheets.get_mut(parent)
            && let Some(symbol) = above.file.sheets.get(place)
        {
            above.children[place] = Some(index);
            sheet.symbol = Some(symbol);
            sheet.parent = Some(parent);
            sheet.path = format!("{}/{}", above.path, symbol.id);
            sheet.path_on_board = format!("{}/{}", above.path_on_board, symbol.id);
            sheet.names.clone_from(&above.names);
            sheet.presence = above.presence.and(symbol.presence);
            sheet.is_fitted = above.is_fitted && symbol.is_fitted;
            sheet.is_simulated = above.is_simulated && symbol.is_simulated;
        }
        let is_named = sheet.parent.is_some() || has_several_tops;
        self.sheets.push(sheet);
        self.things = self.things.saturating_add(new.file.things);
        if self.things > MAX_THINGS {
            let reason = format!("with this sheet, the schematic has more than {MAX_THINGS} symbols, pins and wires");
            return Err(self.error(index, reason));
        }
        let Expanded { text, is_open } = self.expanded(index, new.name);
        let sheet = &mut self.sheets[index];
        if is_named {
            sheet.names.push(text.clone());
        }
        (sheet.name, sheet.is_name_open) = (text, is_open);
        Ok(())
    }

    /// Puts the sheets in this one on the list, so that the first of them comes next.
    fn look_into(
        &self,
        index: usize,
        files: &'a BTreeMap<String, SheetFile>,
        waiting: &mut Vec<Waiting<'a>>,
    ) -> Result<(), KicadError> {
        let sheet = &self.sheets[index];
        // KiCad goes through them from left to right, and those above each other from top to bottom.
        let mut symbols: Vec<_> = sheet.file.sheets.iter().enumerate().collect();
        symbols.sort_by_key(|(_, symbol)| (symbol.at.x, Reverse(symbol.at.y), &symbol.id));
        let mut found = Vec::new();
        for (place, symbol) in symbols {
            let error = |reason: String| {
                let (file, line) = (sheet.file.name.clone(), symbol.origin.line);
                KicadError::Unreadable { file, line, reason }
            };
            let Some((key, file)) = files.get_key_value(&beside(sheet.key, &symbol.link.file)) else { continue };
            if self.ways_up(index).any(|above| self.sheets[above].key == key) {
                return Err(error("this sheet is inside of itself".to_owned()));
            }
            if self.sheets.len() + waiting.len() + found.len() >= MAX_PAGES {
                return Err(error(format!("with this sheet, the schematic has more than {MAX_PAGES} pages")));
            }
            found.push(Waiting { file, key, name: &symbol.name, within: Some((index, place)) });
        }
        waiting.extend(found.into_iter().rev());
        Ok(())
    }

    /// Lists the variables in the names of sheets that nothing has a value for.
    pub fn note_open_names(&self, losses: &mut Losses<'a>) {
        for sheet in self.sheets.iter().filter(|sheet| sheet.is_name_open) {
            if let (Some(parent), Some(symbol)) = (sheet.parent, sheet.symbol) {
                losses.add(&self.sheets[parent].file.name, UNKNOWN_VARIABLES, symbol.origin);
            }
        }
    }

    /// The names that stand for several nets at once, with their members. KiCad knows all of them on every sheet.
    pub fn bus_aliases(&self) -> BTreeMap<&str, &[String]> {
        let of_sheets = self.sheets.iter().flat_map(|sheet| &sheet.file.aliases);
        let all = self.settings.bus_aliases.iter().chain(of_sheets);
        all.map(|(name, members)| (name.as_str(), members.as_slice())).collect()
    }

    /// The sheet, the one it is in, and so on up to the top-level one.
    fn ways_up(&self, sheet: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(sheet), |sheet| self.sheets.get(*sheet)?.parent)
    }

    /// An error about a sheet as a whole. It stands where the sheet is used.
    fn error(&self, sheet: usize, reason: String) -> KicadError {
        let above = self.sheets[sheet].parent.map(|parent| &self.sheets[parent]);
        let (file, line) = match (above, self.sheets[sheet].symbol) {
            (Some(above), Some(symbol)) => (&above.file.name, symbol.origin.line),
            _ => (&self.sheets[sheet].file.name, 1),
        };
        KicadError::Unreadable { file: file.clone(), line, reason }
    }

    /// An error at a line of the file that a sheet is read from.
    pub fn error_on(&self, sheet: usize, line: u32, reason: String) -> KicadError {
        KicadError::Unreadable { file: self.sheets[sheet].file.name.clone(), line, reason }
    }

    /// A text on a sheet with everything in it that the sheet, those above it and the project have a value for.
    pub fn expanded(&self, sheet: usize, text: &str) -> Expanded {
        self.expander.expanded(text, &|name| self.variable(sheet, name))
    }

    /// A text at a symbol, in which the fields of the symbol have a value, too. What nothing has one for is listed.
    pub fn shown(
        &self,
        sheet: usize,
        placed: &'a PlacedSymbol,
        reference: &str,
        text: &str,
        losses: &mut Losses<'a>,
    ) -> String {
        let expanded = self.expanded_at(sheet, placed, reference, text);
        if expanded.is_open
            && let Some(sheet) = self.sheets.get(sheet)
        {
            losses.add(&sheet.file.name, UNKNOWN_VARIABLES, placed.origin);
        }
        expanded.text
    }

    pub fn expanded_at(&self, sheet: usize, placed: &PlacedSymbol, reference: &str, text: &str) -> Expanded {
        let value_of = |name: &str| {
            let field = || placed.field(name).map(|field| field.text.as_str());
            let own = if name.eq_ignore_ascii_case(REFERENCE) { Some(reference) } else { field() };
            own.or_else(|| self.variable(sheet, name))
        };
        self.expander.expanded(text, &value_of)
    }

    fn variable(&self, sheet: usize, name: &str) -> Option<&str> {
        let of_sheet = |index: usize| {
            let symbol = self.sheets.get(index)?.symbol?;
            match name {
                "SHEETNAME" => Some(symbol.name.as_str()),
                "SHEETFILE" => Some(symbol.link.file.as_str()),
                _ => symbol.fields.iter().find(|(field, _)| field == name).map(|(_, value)| value.as_str()),
            }
        };
        self.ways_up(sheet).find_map(of_sheet).or_else(|| self.settings.variables.get(name).map(String::as_str))
    }
}
