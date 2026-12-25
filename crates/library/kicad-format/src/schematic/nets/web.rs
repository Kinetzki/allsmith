//! What touches each other on the sheets, as `CONNECTION_GRAPH::updateItemConnectivity` has it.

use std::ops::Range;

use allsmith_electronics_model::{Frame, Pin, PinKind, Point};

use super::joined::Joined;
use crate::{
    KicadError, buses,
    runs::{Effort, NEAR, Runs, Touch},
    schematic::{components::Standing, file::SheetFile, label::Reach, line::Line, tree::Tree},
};

/// Every wire, bus, label and pin of all sheets is an item of its own in `joined`. What KiCad connects on a sheet, and
/// later by its name, belongs together there.
pub(in crate::schematic) struct Web<'s> {
    pub joined: Joined,
    pub sheets: Vec<SheetWeb>,
    /// Of all symbols, sheet after sheet.
    pub pins: Vec<PlacedPin<'s>>,
}

/// The first items of each kind of one sheet. The others follow in the order of the file.
#[derive(Debug, Default, Clone)]
pub(in crate::schematic) struct SheetWeb {
    pub wires: usize,
    buses: usize,
    entries: usize,
    pub labels: usize,
    /// For each sheet symbol, that of its first pin.
    pub sheet_pins: Vec<usize>,
    /// Among all symbols that stand on sheets.
    pub symbols: Range<usize>,
    /// Among the pins of all symbols.
    pub pins: Range<usize>,
}

pub(in crate::schematic) struct PlacedPin<'s> {
    /// Index of its symbol among all that stand on sheets.
    pub owner: usize,
    pub pin: &'s Pin,
    pub item: usize,
    /// As seen from the upper left corner of the page.
    pub at: Point,
}

/// What ends at a place. The numbers are those of the items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Wire(usize),
    Bus(usize),
    Entry(usize),
    Label(usize),
    /// The label of a bus that holds on its sheet alone.
    BusLabel(usize),
    SheetPin(usize),
    Pin(usize),
    Junction,
    /// The mark of a net class, for KiCad a label without a name.
    ClassMark,
    /// A mark for an unused pin, or a pin that must stay unconnected.
    Unused,
}

impl<'s> Web<'s> {
    /// `standing` is sorted by sheet.
    pub fn new(tree: &Tree<'_>, standing: &'s [Standing<'_>]) -> Result<Self, KicadError> {
        let mut web = Self { joined: Joined::default(), sheets: Vec::new(), pins: Vec::new() };
        let mut effort = Effort::new();
        for (index, sheet) in tree.sheets.iter().enumerate() {
            let start = standing.partition_point(|symbol| symbol.sheet < index);
            let end = standing.partition_point(|symbol| symbol.sheet <= index);
            let first_pin = web.pins.len();
            for (owner, symbol) in (start..end).zip(&standing[start..end]) {
                web.add_symbol(owner, symbol);
            }
            let pins = first_pin..web.pins.len();
            let sheet_web = SheetWeb { symbols: start..end, pins, ..web.items_of(sheet.file) };
            web.connect(sheet.file, &sheet_web, &mut effort).ok_or_else(|| too_much(sheet.file))?;
            web.sheets.push(sheet_web);
        }
        Ok(web)
    }

    fn items_of(&mut self, file: &SheetFile) -> SheetWeb {
        SheetWeb {
            wires: self.joined.add(file.wires.len()),
            buses: self.joined.add(file.buses.len()),
            entries: self.joined.add(file.entries.len()),
            labels: self.joined.add(file.labels.len()),
            sheet_pins: file.sheets.iter().map(|sheet| self.joined.add(sheet.pins.len())).collect(),
            ..SheetWeb::default()
        }
    }

    fn add_symbol(&mut self, owner: usize, symbol: &'s Standing<'_>) {
        let placed = symbol.placed;
        let frame = Frame::on_page(placed.at, placed.turn, placed.is_mirrored);
        let first = self.pins.len();
        for pin in symbol.pins() {
            let item = self.joined.add(1);
            self.pins.push(PlacedPin { owner, pin, item, at: frame.point(pin.at) });
        }
        let pins = &self.pins[first..];
        let joints = &symbol.copy.joints;
        if joints.by_number {
            let mut by_number: Vec<_> = pins.iter().map(|pin| (&pin.pin.number, pin.item)).collect();
            by_number.sort_unstable();
            for same in by_number.chunk_by(|a, b| a.0 == b.0) {
                same.iter().for_each(|(_, item)| self.joined.join(same[0].1, *item));
            }
        }
        for group in &joints.groups {
            let of_number = |number: &str| pins.iter().find(|pin| pin.pin.number == number).map(|pin| pin.item);
            let of_member = |member: &String| of_number(member).or_else(|| of_number(first_number(member)?));
            let items: Vec<_> = group.iter().filter_map(of_member).collect();
            self.joined.join_all(&items);
        }
    }

    /// None when there is too much to compare.
    fn connect(&mut self, file: &SheetFile, sheet: &SheetWeb, effort: &mut Effort) -> Option<()> {
        let ends = self.ends(file, sheet);
        let groups: Vec<_> = ends.chunk_by(|a, b| a.0 == b.0).collect();
        // Only there it matters which lines run by.
        let is_special = |end: &End| !matches!(end, End::Wire(_) | End::Bus(_) | End::Pin(_) | End::Unused);
        let special = groups.iter().filter(|group| group.iter().any(|(_, end)| is_special(end)));
        let places: Vec<Point> = special.map(|group| group[0].0).collect();
        let wires = Lines::new(&file.wires, sheet.wires, self);
        let buses = Lines::new(&file.buses, sheet.buses, self);
        let on_wires = wires.runs.touches(&places, NEAR, effort)?;
        let on_buses = buses.runs.touches(&places, NEAR, effort)?;
        let mut place = 0;
        for group in groups {
            let ends = Ends(group);
            let mut passing = Passing::default();
            if group.iter().any(|(_, end)| is_special(end)) {
                passing = Passing { wires: wires.passing(&on_wires, place), buses: buses.passing(&on_buses, place) };
                place += 1;
            }
            self.connect_place(&ends, &passing);
        }
        Some(())
    }

    /// Everything that ends at a place, sorted by place.
    fn ends(&self, file: &SheetFile, sheet: &SheetWeb) -> Vec<(Point, End)> {
        let mut ends = Vec::new();
        let mut add_lines = |lines: &[Line], first: usize, end: fn(usize) -> End| {
            for (item, line) in (first..).zip(lines) {
                ends.extend([(line.from, end(item)), (line.to, end(item))]);
            }
        };
        add_lines(&file.wires, sheet.wires, End::Wire);
        add_lines(&file.buses, sheet.buses, End::Bus);
        add_lines(&file.entries, sheet.entries, End::Entry);
        for (item, label) in (sheet.labels..).zip(&file.labels) {
            let is_bus = label.reach == Reach::Local && buses::parse(&label.name).is_some();
            ends.push((label.at, if is_bus { End::BusLabel(item) } else { End::Label(item) }));
        }
        for (first, symbol) in sheet.sheet_pins.iter().zip(&file.sheets) {
            ends.extend((*first..).zip(&symbol.pins).map(|(item, pin)| (pin.at, End::SheetPin(item))));
        }
        ends.extend(self.pins[sheet.pins.clone()].iter().map(|pin| match pin.pin.kind {
            PinKind::NotConnected => (pin.at, End::Unused),
            _ => (pin.at, End::Pin(pin.item)),
        }));
        ends.extend(file.junctions.iter().map(|at| (*at, End::Junction)));
        ends.extend(file.class_marks.iter().map(|at| (*at, End::ClassMark)));
        ends.extend(file.unused.iter().map(|unused| (unused.at, End::Unused)));
        ends.sort_unstable();
        ends
    }

    fn connect_place(&mut self, ends: &Ends<'_>, passing: &Passing) {
        let mut wires = ends.items(|end| if let End::Wire(item) = end { Some(item) } else { None });
        let mut buses = ends.items(|end| if let End::Bus(item) = end { Some(item) } else { None });
        let names = ends.items(|end| match end {
            End::Label(item) | End::BusLabel(item) | End::SheetPin(item) => Some(item),
            _ => None,
        });
        let pins = ends.items(|end| if let End::Pin(item) = end { Some(item) } else { None });
        let joints = [names.as_slice(), &pins].concat();
        if ends.has(|end| end == End::Junction) {
            wires.extend(passing.wires.iter().filter(|line| line.is_exact).map(|line| line.item));
            buses.extend(passing.buses.iter().filter(|line| line.is_exact).map(|line| line.item));
        }
        let is_label = |end| matches!(end, End::Label(_) | End::BusLabel(_) | End::ClassMark);
        if ends.has(is_label) && passing.wires.len() + passing.buses.len() > 1 {
            wires.extend(passing.wires.iter().map(|line| line.item));
            buses.extend(passing.buses.iter().map(|line| line.item));
        } else if let Some(name) = names.first()
            && pins.is_empty()
            && !ends.has(|end| end == End::Unused)
        {
            // KiCad ties it to the first line that it finds there. One that ends there is connected anyway.
            let wire = passing.wires.first().filter(|_| wires.is_empty());
            let line = passing.buses.first().or(wire);
            line.into_iter().for_each(|line| self.joined.join(*name, line.item));
        }
        // A wire and a bus only meet at a label or pin.
        for items in [&wires, &buses, &joints] {
            self.joined.join_all(items);
        }
        if let Some(joint) = joints.first() {
            wires.first().into_iter().chain(buses.first()).for_each(|line| self.joined.join(*joint, *line));
        }
        // At a bus, the short line at the end of a wire is connected with nothing. Only the names say what is.
        if passing.buses.is_empty() {
            let joint = ends.items(|end| match end {
                End::Label(item) | End::SheetPin(item) | End::Pin(item) => Some(item),
                _ => None,
            });
            for entry in ends.items(|end| if let End::Entry(item) = end { Some(item) } else { None }) {
                wires.first().into_iter().chain(joint.first()).for_each(|item| self.joined.join(entry, *item));
            }
        }
    }
}

/// The `1` of `[1-3]`, of which the reader of symbols makes three pins at the same place.
fn first_number(stacked: &str) -> Option<&str> {
    let numbers = stacked.strip_prefix('[')?.strip_suffix(']')?;
    numbers.split([',', '-']).map(str::trim).find(|number| !number.is_empty())
}

pub(in crate::schematic) fn too_much(file: &SheetFile) -> KicadError {
    let reason = "it has too many slanted wires to find out what they touch".to_owned();
    KicadError::Unreadable { file: file.name.clone(), line: 1, reason }
}

/// What ends at one place.
struct Ends<'e>(&'e [(Point, End)]);

impl Ends<'_> {
    fn items(&self, item: impl Fn(End) -> Option<usize>) -> Vec<usize> {
        self.0.iter().filter_map(|(_, end)| item(*end)).collect()
    }

    fn has(&self, is_it: impl Fn(End) -> bool) -> bool {
        self.0.iter().any(|(_, end)| is_it(*end))
    }
}

/// The lines that lie at a place, ends and all.
#[derive(Default)]
struct Passing {
    wires: Vec<PassingLine>,
    buses: Vec<PassingLine>,
}

struct PassingLine {
    /// Of one of the lines that make up the run.
    item: usize,
    is_exact: bool,
}

/// The wires or the buses of a sheet.
struct Lines {
    runs: Runs,
    /// An item for each run.
    items: Vec<usize>,
}

impl Lines {
    /// Joins those that lie on each other. KiCad's editor makes one line of them.
    fn new(lines: &[Line], first: usize, web: &mut Web<'_>) -> Self {
        let runs = Runs::new(lines.iter().map(|line| (line.from, line.to)));
        let mut items: Vec<Option<usize>> = Vec::new();
        for (item, run) in (first..).zip(&runs.of_lines) {
            let Some(run) = run else { continue };
            if items.len() <= *run {
                items.resize(*run + 1, None);
            }
            match items[*run] {
                Some(other) => web.joined.join(other, item),
                None => items[*run] = Some(item),
            }
        }
        Self { runs, items: items.into_iter().flatten().collect() }
    }

    fn passing(&self, touches: &[Touch], place: usize) -> Vec<PassingLine> {
        let start = touches.partition_point(|touch| touch.place < place);
        let here = touches[start..].iter().take_while(|touch| touch.place == place);
        here.map(|touch| PassingLine { item: self.items[touch.run], is_exact: touch.is_exact }).collect()
    }
}
