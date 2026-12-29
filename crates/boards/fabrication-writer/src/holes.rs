//! Drill files in the Excellon format, laid out as KiCad writes them.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Board, CopperLayer, PadKind, Point, Side};
use allsmith_electronics_state::PlacedFootprint;

use crate::{
    numbers::{rounded_mm, short_mm},
    package::{File, Shows},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Tool {
    diameter: i64,
    /// Otherwise it is for vias, which may be off by more.
    is_for_components: bool,
}

/// How a slot is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slots {
    /// The tool goes down at one end and moves to the other.
    Routed,
    /// As one line to drill, which KiCad calls the alternate form.
    Drilled,
}

/// Where the middle of each tool starts and ends. At a round hole both are the same.
type Holes = BTreeMap<Tool, Vec<[Point; 2]>>;

/// One file for plated holes, one for others, and one for each further pair of layers that vias join. The first two
/// are there even without holes, so that nobody has to ask for them.
pub fn files(board: &Board, footprints: &[&PlacedFootprint], slots: Slots) -> Vec<File> {
    let mut plated = Holes::new();
    let mut unplated = Holes::new();
    let mut between: BTreeMap<[CopperLayer; 2], Holes> = BTreeMap::new();
    for pad in footprints.iter().flat_map(|footprint| footprint.pads()) {
        let (Some(size), Some(hole)) = (pad.pad.hole, &pad.hole) else { continue };
        let [Some(from), Some(to)] = [hole.core.first(), hole.core.last()] else { continue };
        let holes = if pad.pad.kind == PadKind::Hole { &mut unplated } else { &mut plated };
        let tool = Tool { diameter: size.smaller().nm(), is_for_components: true };
        holes.entry(tool).or_default().push([*from, *to]);
    }
    for via in &board.vias {
        let ends = [via.from.min(via.to), via.from.max(via.to)];
        let is_through = ends == [CopperLayer::FRONT, CopperLayer::BACK];
        let holes = if is_through { &mut plated } else { between.entry(ends).or_default() };
        let tool = Tool { diameter: via.hole.nm(), is_for_components: false };
        holes.entry(tool).or_default().push([via.at; 2]);
    }
    let count = board.copper_layers;
    let through = [
        file("PTH", &format!("Plated,1,{count},PTH"), "Plated,PTH", plated, slots),
        file("NPTH", &format!("NonPlated,1,{count},NPTH"), "NonPlated,NPTH", unplated, slots),
    ];
    let others = between.into_iter().map(|(ends, holes)| {
        let [from, to] = ends.map(|end| CopperLayer::stack(count).take_while(|layer| *layer < end).count() + 1);
        let kind = if ends.iter().any(|end| end.side().is_some()) { "Blind" } else { "Buried" };
        file(&ends.map(name).join("-"), &format!("Plated,{from},{to},{kind}"), "Plated,Buried", holes, slots)
    });
    through.into_iter().chain(others).collect()
}

/// As KiCad calls layers in the names of drill files.
fn name(layer: CopperLayer) -> String {
    match layer.side() {
        Some(Side::Front) => "front".to_owned(),
        Some(Side::Back) => "back".to_owned(),
        None => layer.to_string().replace(".Cu", "").to_lowercase(),
    }
}

/// `content` and `plating` as the attributes for them say it.
fn file(name: &str, content: &str, plating: &str, mut holes: Holes, slots: Slots) -> File {
    let version = env!("CARGO_PKG_VERSION");
    let mut text = format!(
        "M48\n\
         ; DRILL file allsmith {version}\n\
         ; FORMAT={{-:-/ absolute / metric / decimal}}\n\
         ; #@! TF.GenerationSoftware,allsmith,allsmith,{version}\n\
         ; #@! TF.FileFunction,{content}\n\
         FMAT,2\n\
         METRIC\n"
    );
    for (tool, number) in holes.keys().zip(1..) {
        let purpose = if tool.is_for_components { "ComponentDrill" } else { "ViaDrill" };
        let diameter = rounded_mm(tool.diameter);
        text.push_str(&format!("; #@! TA.AperFunction,{plating},{purpose}\nT{number}C{diameter}\n"));
    }
    text.push_str("%\nG90\nG05\n");
    holes.values_mut().for_each(|holes| holes.sort_unstable());
    let is_round = |[from, to]: &&[Point; 2]| from == to;
    for (holes, number) in holes.values().zip(1..) {
        let places: String = holes.iter().filter(is_round).map(|[at, _]| place(*at) + "\n").collect();
        choose_and_drill(&mut text, number, &places);
    }
    for (holes, number) in holes.values().zip(1..) {
        let ways = holes.iter().filter(|way| !is_round(way));
        let ways: String = ways.map(|[from, to]| slots.cut(*from, *to)).collect();
        choose_and_drill(&mut text, number, &ways);
    }
    text.push_str("M30\n");
    let shows = Shows { function: content.to_owned(), polarity: None, format: "NC" };
    File { name: format!("{name}.drl"), content: text, shows: Some(shows) }
}

fn choose_and_drill(text: &mut String, tool: usize, holes: &str) {
    if !holes.is_empty() {
        text.push_str(&format!("T{tool}\n{holes}"));
    }
}

impl Slots {
    fn cut(self, from: Point, to: Point) -> String {
        let [from, to] = [from, to].map(place);
        match self {
            Self::Routed => format!("G00{from}\nM15\nG01{to}\nM16\nG05\n"),
            Self::Drilled => format!("{from}G85{to}\nG05\n"),
        }
    }
}

fn place(point: Point) -> String {
    format!("X{}Y{}", short_mm(point.x), short_mm(point.y))
}
