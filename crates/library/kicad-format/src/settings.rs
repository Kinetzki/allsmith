//! Reads `.kicad_pro`: the names of the top-level sheets, and the rules of the board.

pub(crate) mod classes;

use std::collections::BTreeMap;

use allsmith_electronics_model::{Length, Minimums, NetName, Rules, limits::MAX_SPOKES};
use serde::{Deserialize, Deserializer};

use crate::{KicadError, LeftOut, Reading, Source, escapes, settings::classes::Classes};

/// KiCad's own stay far below 1 MB.
const MAX_BYTES: usize = 10_000_000;

#[derive(Default)]
pub(crate) struct Settings {
    /// Since KiCad 10. Empty in older files, whose only top-level sheet has the name of the project.
    pub sheets: Vec<TopSheet>,
    /// What `${NAME}` stands for in texts.
    pub variables: BTreeMap<String, String>,
    /// Names for several nets at once, and what they stand for. Older versions keep them in the sheets.
    pub bus_aliases: BTreeMap<String, Vec<String>>,
    minimums: Minimums,
    classes: Classes,
    /// What is lost without a board, which is where the classes of the nets are kept here.
    pub named_classes: Option<LeftOut>,
    /// The file with the tabs of the simulator, seen from the folder of the project, and what is lost without it.
    pub workbook: Option<(String, LeftOut)>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct TopSheet {
    /// KiCad gives an only one the name of the project.
    pub name: String,
    /// Seen from the folder of the project.
    #[serde(rename = "filename")]
    pub file: String,
}

impl Settings {
    /// KiCad's patterns for names become the nets that they match, one class for each (A181).
    pub fn rules<'n>(&self, nets: impl Iterator<Item = &'n NetName>) -> Rules {
        let (default, classes) = (self.classes.usual(), self.classes.for_nets(nets));
        Rules { minimum: self.minimums, default, classes, ..Rules::default() }
    }
}

/// The parts of the file that mean something here. KiCad writes `null` for some that are empty.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Contents {
    #[serde(deserialize_with = "or_default")]
    board: BoardPart,
    #[serde(deserialize_with = "or_default")]
    erc: CheckPart,
    #[serde(deserialize_with = "or_default")]
    net_settings: classes::NetSettings,
    #[serde(deserialize_with = "or_default")]
    schematic: SchematicPart,
    #[serde(deserialize_with = "or_default")]
    text_variables: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BoardPart {
    #[serde(deserialize_with = "or_default")]
    design_settings: DesignSettings,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct DesignSettings {
    #[serde(deserialize_with = "or_default")]
    drc_exclusions: Vec<serde::de::IgnoredAny>,
    #[serde(deserialize_with = "or_default")]
    rules: BoardRules,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CheckPart {
    #[serde(deserialize_with = "or_default")]
    erc_exclusions: Vec<serde::de::IgnoredAny>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SchematicPart {
    #[serde(deserialize_with = "or_default")]
    bus_aliases: BTreeMap<String, Vec<String>>,
    #[serde(deserialize_with = "or_default")]
    ngspice: SimulatorPart,
    #[serde(deserialize_with = "or_default")]
    top_level_sheets: Vec<TopSheet>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SimulatorPart {
    #[serde(deserialize_with = "or_default")]
    workbook_filename: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BoardRules {
    min_clearance: Option<Length>,
    min_track_width: Option<Length>,
    min_via_diameter: Option<Length>,
    min_through_hole_diameter: Option<Length>,
    min_via_annular_width: Option<Length>,
    min_copper_edge_clearance: Option<Length>,
    min_hole_clearance: Option<Length>,
    min_hole_to_hole: Option<Length>,
    min_resolved_spokes: Option<i64>,
}

impl BoardRules {
    /// A distance below zero is KiCad's way to say that an old project had none.
    fn minimums(&self) -> Minimums {
        let usual = Minimums::default();
        let given = |value: Option<Length>, usual: Length| value.map_or(usual, |value| value.max(Length::ZERO));
        let spokes = self.min_resolved_spokes.and_then(|count| u8::try_from(count).ok());
        Minimums {
            clearance: given(self.min_clearance, usual.clearance),
            track_width: given(self.min_track_width, usual.track_width),
            via_diameter: given(self.min_via_diameter, usual.via_diameter),
            hole: given(self.min_through_hole_diameter, usual.hole),
            ring: given(self.min_via_annular_width, usual.ring),
            copper_to_edge: given(self.min_copper_edge_clearance, usual.copper_to_edge),
            copper_to_hole: given(self.min_hole_clearance, usual.copper_to_hole),
            hole_to_hole: given(self.min_hole_to_hole, usual.hole_to_hole),
            // Like KiCad, which does not take a number out of this range either.
            spokes: spokes.filter(|count| *count <= MAX_SPOKES).unwrap_or(usual.spokes),
        }
    }
}

/// KiCad drops the blanks around names, and names without anything else.
fn trimmed((name, members): (String, Vec<String>)) -> (String, Vec<String>) {
    let members = members.iter().map(|member| member.trim()).filter(|member| !member.is_empty());
    (name.trim().to_owned(), members.map(str::to_owned).collect())
}

pub(crate) fn or_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(value: D) -> Result<T, D::Error> {
    Option::deserialize(value).map(Option::unwrap_or_default)
}

pub(crate) fn read(source: Source<'_>) -> Result<Reading<Settings>, KicadError> {
    let refused = |line: usize, reason: String| {
        let line = line.max(1) as u32;
        KicadError::Unreadable { file: source.file.to_owned(), line, reason }
    };
    if source.text.len() > MAX_BYTES {
        return Err(refused(1, format!("it is larger than {} MB", MAX_BYTES / 1_000_000)));
    }
    let contents: Contents =
        serde_json::from_str(source.text).map_err(|error| refused(error.line(), error.to_string()))?;
    let mut left_out = Vec::new();
    let entry = |what: String, count: usize, at: &str| {
        let line = line_of(source.text, at);
        (count > 0).then(|| LeftOut { file: source.file.to_owned(), what, count: count as u32, line })
    };
    let mut leave_out = |what: String, count: usize, at: &str| left_out.extend(entry(what, count, at));
    let accepted = |check: &str| format!("violations accepted in KiCad's check of the {check}");
    leave_out(accepted("schematic"), contents.erc.erc_exclusions.len(), "\"erc_exclusions\"");
    leave_out(accepted("board"), contents.board.design_settings.drc_exclusions.len(), "\"drc_exclusions\"");
    let (classes, refusals) = Classes::new(contents.net_settings);
    for refusal in refusals {
        leave_out(refusal, 1, "\"net_settings\"");
    }
    let minimums = contents.board.design_settings.rules.minimums();
    let SchematicPart { top_level_sheets: sheets, bus_aliases, ngspice } = contents.schematic;
    let tabs = ngspice.workbook_filename;
    let without_tabs =
        entry(format!("the tabs of the simulator, whose file {tabs} is missing"), 1, "\"workbook_filename\"");
    let shown = |sheet: TopSheet| TopSheet { name: escapes::plain(&sheet.name).into_owned(), ..sheet };
    let settings = Settings {
        sheets: sheets.into_iter().map(shown).collect(),
        variables: contents.text_variables,
        bus_aliases: bus_aliases.into_iter().map(trimmed).filter(|(name, _)| !name.is_empty()).collect(),
        minimums,
        named_classes: entry("net classes, because there is no board".to_owned(), classes.named(), "\"net_settings\""),
        workbook: Some(tabs).filter(|tabs| !tabs.is_empty()).zip(without_tabs),
        classes,
    };
    Ok(Reading { item: settings, left_out })
}

/// `.kicad_dru` holds rules that someone wrote for this board (A127).
pub(crate) fn own_rules(source: Source<'_>) -> Result<Reading<()>, KicadError> {
    let is_rule = |line: &&str| line.trim_start().starts_with("(rule");
    let count = source.text.lines().filter(is_rule).count() as u32;
    let line = source.text.lines().take_while(|line| !is_rule(line)).count() as u32 + 1;
    let rules = LeftOut { file: source.file.to_owned(), what: "own rules".to_owned(), count, line };
    Ok(Reading { item: (), left_out: Some(rules).filter(|rules| rules.count > 0).into_iter().collect() })
}

/// Where the words stand first.
pub(crate) fn line_of(text: &str, words: &str) -> u32 {
    let before = text.find(words).map_or("", |at| &text[..at]);
    1 + before.bytes().filter(|byte| *byte == b'\n').count() as u32
}
