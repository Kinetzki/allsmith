//! T-FILL-06: copper areas come out as KiCad itself fills them.

use std::{collections::BTreeMap, fs, path::PathBuf};

use allsmith_electronics_model::{AreaKind, MAX_DEVIATION, Point, Region};
use serde::Deserialize;

use super::{
    kicad::Demos,
    ours,
    python::ask,
    support::{FILE, board_file},
};

/// With 2 and with 4 copper layers, and one with 37 areas.
const BOARDS: [&str; 6] =
    ["StickHub", "interf_u", "tinytapeout-demo", "kit-dev-coldfire-xilinx_5213", "video", "One-Air-Max"];
/// Works in KiCad's own Python.
const SCRIPT: &str = include_str!("fills.py");
/// One part in a hundred of a surface.
const ERROR: f64 = 0.01;

/// In square millimetres.
struct Surface {
    ours: f64,
    theirs: f64,
    /// A strip along the outline that is as wide as curves may deviate.
    strip: f64,
}

impl Surface {
    fn is_right(&self) -> bool {
        (self.ours - self.theirs).abs() <= ERROR * self.theirs
    }

    fn is_nearly_right(&self) -> bool {
        (self.ours - self.theirs).abs() <= self.strip
    }
}

#[derive(Deserialize)]
struct KicadArea {
    net: String,
    /// In square nanometres, by layer.
    surfaces: BTreeMap<String, f64>,
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_fill_06_areas_of_the_demo_boards_have_the_surface_that_kicad_gives_them() {
    assert_same_surfaces(&Demos::copied().named(&BOARDS));
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_fill_06_an_outline_that_crosses_itself_covers_what_it_does_in_kicad() {
    let outlines = [
        "(xy 105 105) (xy 115 115) (xy 115 105) (xy 105 115)",
        "(xy 125 105) (xy 135 105) (xy 135 115) (xy 126 115) (xy 126 106) (xy 134 106) (xy 134 114) (xy 125 114)",
        "(xy 145 105) (xy 157 105) (xy 157 103) (xy 155 103) (xy 155 115) (xy 145 115)",
        // A star with five points, in whose middle something is cut out.
        "(xy 170 102) (xy 176 120) (xy 160.5 109) (xy 179.5 109) (xy 164 120))) \
            (polygon (pts (xy 168 109) (xy 172 109) (xy 172 113) (xy 168 113)",
    ];
    let areas = outlines.map(|corners| {
        format!(
            "(zone (net \"GND\") (layers \"F.Cu\" \"B.Cu\") (connect_pads (clearance 0.3)) (min_thickness 0.25)
            (fill yes (thermal_gap 0.3) (thermal_bridge_width 0.3) (island_removal_mode 1)) (polygon (pts {corners})))"
        )
    });
    let track = "(segment (start 100 110) (end 185 111) (width 0.3) (layer \"F.Cu\") (net \"SDA\"))";
    let folder = tempfile::tempdir().unwrap();
    let board = folder.path().join(FILE);
    fs::write(&board, board_file(&(areas.concat() + track))).unwrap();
    assert_same_surfaces(&[board]);
}

fn assert_same_surfaces(boards: &[PathBuf]) {
    let (kicad, _): (Vec<Vec<KicadArea>>, _) = ask(SCRIPT, boards);
    let mut report = String::new();
    for (path, kicad) in boards.iter().zip(&kicad) {
        let name = path.file_stem().unwrap().to_string_lossy();
        let state = ours::settled(ours::read(path).item);
        let areas = state.board.areas.iter().filter(|area| matches!(area.kind, AreaKind::Copper { .. }));
        let areas: Vec<_> = areas.collect();
        assert_eq!(areas.len(), kicad.len(), "{name}: the number of areas");
        let mut surfaces: BTreeMap<(&str, &str), Vec<Surface>> = BTreeMap::new();
        for (area, kicad) in areas.iter().zip(kicad) {
            let strip = length_of(&area.outline) * MAX_DEVIATION / 1e12;
            for (layer, theirs) in &kicad.surfaces {
                let filled =
                    state.areas.iter().find(|filled| filled.area == area.id && filled.layer.to_string() == *layer);
                let filled = filled.unwrap_or_else(|| panic!("{name}: the area of {} is not on {layer}", kicad.net));
                let ours = filled.pieces.iter().map(Region::area).sum();
                let of_net = surfaces.entry((&kicad.net, layer)).or_default();
                of_net.push(Surface { ours, theirs: theirs / 1e12, strip });
            }
        }
        for ((net, layer), areas) in surfaces {
            let sum = |of: fn(&Surface) -> f64| areas.iter().map(of).sum();
            let in_all = Surface { ours: sum(|one| one.ours), theirs: sum(|one| one.theirs), strip: 0.0 };
            // Where two areas of a net overlap, a strip of a few micrometres between them goes to one or the other. It is
            // the same copper, so there it is enough that the net has the right surface.
            let is_shared = areas.len() > 1 && in_all.is_right();
            for area in areas.iter().filter(|area| !area.is_right() && !(is_shared && area.is_nearly_right())) {
                let Surface { ours, theirs, .. } = area;
                report += &format!("{name}: {net} on {layer} has {theirs:.3} mm² in KiCad, and {ours:.3} here\n");
            }
        }
    }
    assert!(report.is_empty(), "\n{report}");
}

/// In nanometres.
fn length_of(outline: &[Point]) -> f64 {
    let next = outline.iter().cycle().skip(1);
    outline.iter().zip(next).map(|(a, b)| ((b.x - a.x) as f64).hypot((b.y - a.y) as f64)).sum()
}
