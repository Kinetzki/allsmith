//! What one file of a schematic says.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Point, Size};

use super::{
    copies::{Copy, CopyText, pieces},
    label::{Label, Reach, Text, read_label, read_text, read_text_box},
    line::{Line, Unused, read_class_mark, read_entry, read_line, read_place},
    losses::Numbers,
    paper,
    placed::PlacedSymbol,
    sheet::{SheetLink, SheetSymbol, page_number},
};
use crate::{
    KicadError, LeftOut, Reading, Source,
    left_out::LeftOuts,
    reader::{List, Reader, shortened},
    version::{Header, SCHEMATICS},
};

/// What the symbols of one file may take up: pins, texts and corners of drawings in all their units.
const MAX_PIECES: usize = 2_000_000;

/// What one file says. It can stand for several sheets, so nothing here depends on which of them it is.
pub(crate) struct SheetFile {
    pub(super) name: String,
    /// Whether allsmith wrote it.
    pub(super) is_ours: bool,
    /// Of the sheet itself when it is a top-level one. All others have the id of their symbol.
    pub(super) id: String,
    pub(super) size: Size,
    /// Of a top-level sheet.
    pub(super) page_number: Option<String>,
    /// Names for several nets at once, and what they stand for.
    pub(super) aliases: BTreeMap<String, Vec<String>>,
    /// By their names in the file, and by the body that they show.
    pub(super) copies: BTreeMap<(String, u32), Copy>,
    pub(super) symbols: Vec<PlacedSymbol>,
    pub(super) sheets: Vec<SheetSymbol>,
    pub(super) wires: Vec<Line>,
    pub(super) buses: Vec<Line>,
    /// The short lines with which wires enter buses.
    pub(super) entries: Vec<Line>,
    pub(super) junctions: Vec<Point>,
    /// Where marks of net classes stand.
    pub(super) class_marks: Vec<Point>,
    pub(super) unused: Vec<Unused>,
    pub(super) labels: Vec<Label>,
    pub(super) texts: Vec<Text>,
    /// How much every use of the file adds to the schematic.
    pub(super) things: usize,
}

/// While the file is read.
struct Contents<'a> {
    file: SheetFile,
    copies: BTreeMap<String, CopyText<'a>>,
    numbers: Numbers,
    left_out: LeftOuts,
}

impl SheetFile {
    pub fn read(source: Source<'_>) -> Result<Reading<Self>, KicadError> {
        let mut reader = Reader::new(source)?;
        let Some(mut root) = reader.root(&["kicad_sch"])? else { return Err(not_a_schematic(source)) };
        let mut header = Header::default();
        let mut contents = Contents::new(source.file);
        while let Some(mut list) = root.next_list()? {
            if !header.takes(&mut list)? {
                let format = header.check(&SCHEMATICS, source.file)?;
                contents.read_item(&mut list, format)?;
            }
        }
        root.check_end()?;
        let format = header.check(&SCHEMATICS, source.file)?;
        contents.file.is_ours = header.is_ours;
        contents.complete(format)
    }

    pub fn sheets(&self) -> impl Iterator<Item = &SheetLink> {
        self.sheets.iter().map(|sheet| &sheet.link)
    }
}

fn not_a_schematic(source: Source<'_>) -> KicadError {
    let file = source.file.to_owned();
    if source.text.trim_start().starts_with("EESchema Schematic File") {
        return KicadError::Version { file, found: "5 or older".to_owned() };
    }
    KicadError::Unreadable { file, line: 1, reason: "this is not a schematic of KiCad".to_owned() }
}

impl<'a> Contents<'a> {
    fn new(name: &str) -> Self {
        let file = SheetFile {
            name: name.to_owned(),
            is_ours: false,
            id: String::new(),
            size: paper::USUAL,
            page_number: None,
            aliases: BTreeMap::new(),
            copies: BTreeMap::new(),
            symbols: Vec::new(),
            sheets: Vec::new(),
            wires: Vec::new(),
            buses: Vec::new(),
            entries: Vec::new(),
            junctions: Vec::new(),
            class_marks: Vec::new(),
            unused: Vec::new(),
            labels: Vec::new(),
            texts: Vec::new(),
            things: 0,
        };
        Self { file, copies: BTreeMap::new(), numbers: Numbers::default(), left_out: LeftOuts::default() }
    }

    fn read_item(&mut self, list: &mut List<'_, 'a>, format: u32) -> Result<(), KicadError> {
        let (file, left_out) = (&mut self.file, &mut self.left_out);
        match list.name() {
            "uuid" => file.id = list.id()?,
            "paper" => file.size = paper::read(list)?,
            "lib_symbols" => {
                while let Some(mut item) = list.next_list()? {
                    if item.name() != "symbol" {
                        return Err(item.error(format!("`{}` is no symbol", shortened(item.name()))));
                    }
                    let (name, copy) = CopyText::read(&mut item)?;
                    self.copies.insert(name, copy);
                }
            }
            "symbol" => {
                let origin = self.numbers.next(list);
                file.symbols.push(PlacedSymbol::read(list, origin, format, left_out)?);
            }
            "sheet" => file.sheets.push(SheetSymbol::read(list, &mut self.numbers, format, left_out)?),
            "wire" => {
                let origin = self.numbers.next(list);
                file.wires.push(read_line(list, origin, left_out)?);
            }
            "bus" => {
                left_out.add("buses, whose nets are kept by name", list);
                let origin = self.numbers.next(list);
                file.buses.push(read_line(list, origin, left_out)?);
            }
            "bus_entry" => {
                let origin = self.numbers.next(list);
                file.entries.push(read_entry(list, origin, left_out)?);
            }
            "junction" => file.junctions.push(read_place(list, left_out)?),
            "no_connect" => {
                let origin = self.numbers.next(list);
                file.unused.push(Unused { origin, at: read_place(list, left_out)? });
            }
            "netclass_flag" | "directive_label" => {
                left_out.add("net class marks", list);
                file.class_marks.push(read_class_mark(list)?);
            }
            "label" => self.read_label(list, Reach::Local, format)?,
            "hierarchical_label" => self.read_label(list, Reach::Hierarchical, format)?,
            "global_label" => self.read_label(list, Reach::Global, format)?,
            "text" => {
                let origin = self.numbers.next(list);
                file.texts.push(read_text(list, origin, left_out)?);
            }
            "text_box" => {
                let origin = self.numbers.next(list);
                file.texts.push(read_text_box(list, origin, left_out)?);
            }
            "bus_alias" => {
                let (name, members) = read_alias(list)?;
                file.aliases.insert(name, members);
            }
            "sheet_instances" => file.page_number = read_page_number(list)?,
            "embedded_fonts" => left_out.add_if_set("embedded fonts", list)?,
            name => match lost(name) {
                Some(what) => left_out.add(what, list),
                None => left_out.add_unknown(list),
            },
        }
        Ok(())
    }

    fn read_label(&mut self, list: &mut List<'_, '_>, reach: Reach, format: u32) -> Result<(), KicadError> {
        let origin = self.numbers.next(list);
        self.file.labels.push(read_label(list, origin, reach, format, &mut self.left_out)?);
        Ok(())
    }

    /// Reads the copies of the symbols, of which only those count that stand on the sheet.
    fn complete(self, format: u32) -> Result<Reading<SheetFile>, KicadError> {
        let Self { mut file, copies, left_out, .. } = self;
        let mut left_out = left_out.into_list();
        let mut count = 0;
        for placed in &file.symbols {
            let key = (placed.copy.clone(), placed.body_style);
            let Some(copy) = copies.get(&placed.copy) else { continue };
            if file.copies.contains_key(&key) {
                continue;
            }
            let (copy, mut losses) = copy.complete(&file.name, placed.body_style, format)?;
            count += copy.symbol.as_ref().map_or(0, pieces);
            if count > MAX_PIECES {
                let reason = format!("its symbols have more than {MAX_PIECES} pins, texts and corners");
                return Err(KicadError::Unreadable { file: file.name, line: placed.origin.line, reason });
            }
            left_out.append(&mut losses);
            file.copies.insert(key, copy);
        }
        file.things = things(&file);
        Ok(Reading { item: file, left_out: joined(left_out) })
    }
}

/// Counts what a sheet of this file adds to a schematic. Long texts and lists count by their length.
fn things(file: &SheetFile) -> usize {
    let long = |text: &str| 1 + text.len() / 100;
    let of_symbol = |symbol: &PlacedSymbol| {
        let copy = file.copies.get(&(symbol.copy.clone(), symbol.body_style));
        let pins = copy.and_then(|copy| copy.symbol.as_ref().ok()).map_or(0, |part| part.pins().count());
        let fields: usize = symbol.fields.iter().map(|field| long(&field.text)).sum();
        1 + pins + fields + symbol.instances.len() / 10
    };
    let of_sheet = |sheet: &SheetSymbol| {
        1 + sheet.pins.iter().map(|pin| long(&pin.name)).sum::<usize>() + sheet.numbers.len() / 10
    };
    let lines = file.wires.len() + file.buses.len() + file.entries.len();
    lines
        + file.junctions.len()
        + file.class_marks.len()
        + file.unused.len()
        + file.symbols.iter().map(of_symbol).sum::<usize>()
        + file.sheets.iter().map(of_sheet).sum::<usize>()
        + file.labels.iter().map(|label| long(&label.name)).sum::<usize>()
        + file.texts.iter().map(|text| long(&text.text)).sum::<usize>()
}

/// What our model has no place for.
fn lost(name: &str) -> Option<&'static str> {
    Some(match name {
        "arc" | "bezier" | "circle" | "polyline" | "rectangle" => "drawings",
        "image" => "pictures",
        "table" => "tables",
        "title_block" => "title blocks",
        "group" => "groups",
        "rule_area" => "rule areas",
        "embedded_files" => "embedded files",
        _ => return None,
    })
}

/// `(bus_alias "USB" (members "DP" "DM"))`
fn read_alias(list: &mut List<'_, '_>) -> Result<(String, Vec<String>), KicadError> {
    let name = list.text()?.into_owned();
    let mut members = Vec::new();
    while let Some(mut item) = list.next_list()? {
        if item.name() == "members" {
            while let Some(word) = item.next_word()? {
                members.push(word.text().into_owned());
            }
        }
    }
    Ok((name, members))
}

/// `(sheet_instances (path "/" (page "1")))`
fn read_page_number(list: &mut List<'_, '_>) -> Result<Option<String>, KicadError> {
    let mut number = None;
    while let Some(mut of_path) = list.next_list()? {
        let is_top = of_path.id()? == "/";
        while let Some(mut item) = of_path.next_list()? {
            if is_top && item.name() == "page" {
                number = Some(page_number(&mut item)?);
            }
        }
    }
    Ok(number)
}

/// One entry for each kind of loss, in the order in which they stand in the file.
fn joined(left_out: Vec<LeftOut>) -> Vec<LeftOut> {
    let mut by_kind: BTreeMap<String, LeftOut> = BTreeMap::new();
    for loss in left_out {
        match by_kind.get_mut(&loss.what) {
            Some(known) => {
                known.count = known.count.saturating_add(loss.count);
                known.line = known.line.min(loss.line);
            }
            None => {
                by_kind.insert(loss.what.clone(), loss);
            }
        }
    }
    let mut joined: Vec<_> = by_kind.into_values().collect();
    joined.sort_by_key(|loss| loss.line);
    joined
}
