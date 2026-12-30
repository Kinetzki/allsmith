//! `.kicad_pro`. KiCad takes its own values for everything that is not in it.

use allsmith_electronics_model::{Minimums, NetClass, Rules};
use allsmith_electronics_state::BoardState;
use serde_json::{Value, json};

use super::patterns;
use crate::{
    left_out::LeftOuts,
    write::{names::Names, schematic::Sheet},
};

/// Those of KiCad 10, so that it does not take the file for an old one.
const PROJECT_VERSION: u32 = 3;
const BOARD_VERSION: u32 = 2;
const NETS_VERSION: u32 = 5;
const SCHEMATIC_VERSION: u32 = 1;
/// Of the class for every net that no other class claims. The lowest number counts first.
const LAST: i64 = i32::MAX as i64;
/// Stands for the usual one.
const NO_COLOUR: &str = "rgba(0, 0, 0, 0.000)";

/// `sheets` are those of the circuit, if there is one.
pub(super) fn write(names: &Names, sheets: &[Sheet], board: Option<&BoardState>) -> String {
    let project = &names.project;
    let mut settings = json!({
        "meta": { "filename": format!("{project}.kicad_pro"), "version": PROJECT_VERSION },
    });
    if let Some(first) = sheets.first() {
        let id = first.id();
        settings["schematic"] = json!({
            "meta": { "version": SCHEMATIC_VERSION },
            "top_level_sheets": [{ "filename": first.file, "name": first.name, "uuid": id }],
        });
        settings["sheets"] = sheets.iter().map(|sheet| json!([sheet.id(), sheet.name])).collect();
    }
    if let Some(state) = board {
        let rules = &state.board.rules;
        settings["board"] = json!({
            "design_settings": { "meta": { "version": BOARD_VERSION }, "rules": minimums(&rules.minimum) },
        });
        settings["net_settings"] = nets(rules, names);
    }
    settings.sort_all_objects();
    format!("{settings:#}\n")
}

/// Lists the rules that have no place in it.
pub(super) fn note_rules(left_out: &mut LeftOuts, rules: &Rules, file: &str) {
    let Rules { minimum: _, default, classes, warmer_by } = rules;
    let classes = || std::iter::once(default).chain(classes.iter().map(|named| &named.class));
    let mut add = |what: &str, count: usize| (0..count).for_each(|_| left_out.add_unwritten(what, file));
    add("currents of net classes", classes().filter(|class| class.current.is_some()).count());
    add("that net classes need unbroken ground", classes().filter(|class| class.needs_ground).count());
    add("how much warmer copper may get", usize::from(*warmer_by != Rules::default().warmer_by));
}

fn minimums(minimums: &Minimums) -> Value {
    let Minimums {
        clearance,
        track_width,
        via_diameter,
        hole,
        ring,
        copper_to_edge,
        copper_to_hole,
        hole_to_hole,
        spokes,
    } = *minimums;
    json!({
        "min_clearance": clearance.mm(),
        "min_copper_edge_clearance": copper_to_edge.mm(),
        "min_hole_clearance": copper_to_hole.mm(),
        "min_hole_to_hole": hole_to_hole.mm(),
        "min_resolved_spokes": spokes,
        "min_through_hole_diameter": hole.mm(),
        "min_track_width": track_width.mm(),
        "min_via_annular_width": ring.mm(),
        "min_via_diameter": via_diameter.mm(),
    })
}

fn nets(rules: &Rules, names: &Names) -> Value {
    let named = rules.classes.iter().zip(0..).map(|(named, priority)| class(&named.name, &named.class, priority));
    let mut others: Vec<(&str, Value)> = rules.classes.iter().map(|named| &*named.name).zip(named).collect();
    others.sort_by_key(|(name, _)| *name);
    let usual = class(Rules::DEFAULT, &rules.default, LAST);
    let classes: Vec<Value> = std::iter::once(usual).chain(others.into_iter().map(|(_, class)| class)).collect();
    let patterns = patterns::of(&rules.classes, &names.nets);
    let patterns: Vec<Value> =
        patterns.into_iter().map(|(class, pattern)| json!({ "netclass": class, "pattern": pattern })).collect();
    json!({
        "classes": classes,
        "meta": { "version": NETS_VERSION },
        "net_colors": {},
        "netclass_assignments": {},
        "netclass_patterns": patterns,
    })
}

/// With KiCad's own values for what our classes do not have.
fn class(name: &str, class: &NetClass, priority: i64) -> Value {
    json!({
        "bus_width": 12,
        "clearance": class.clearance.mm(),
        "diff_pair_gap": 0.25,
        "diff_pair_via_gap": 0.25,
        "diff_pair_width": 0.2,
        "line_style": 0,
        "microvia_diameter": 0.3,
        "microvia_drill": 0.1,
        "name": name,
        "pcb_color": NO_COLOUR,
        "priority": priority,
        "schematic_color": NO_COLOUR,
        "track_width": class.track_width.mm(),
        "tuning_profile": "",
        "via_diameter": class.via_diameter.mm(),
        "via_drill": class.via_hole.mm(),
        "wire_width": 6,
    })
}
