//! T-FILL-06: the copper areas of KiCad's demo boards come out as KiCad itself fills them.

use std::collections::BTreeMap;

use allsmith_electronics_model::{AreaKind, MAX_DEVIATION, Point, Region};
use serde::Deserialize;

use super::{kicad::Demos, ours, python::ask};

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
fn t_fill_06_areas_have_the_surface_that_kicad_gives_them() {
    let demos = Demos::copied();
    let boards = demos.named(&BOARDS);
    let (kicad, _): (Vec<Vec<KicadArea>>, _) = ask(SCRIPT, &boards);
    let mut report = String::new();
    for ((path, kicad), name) in boards.iter().zip(&kicad).zip(BOARDS) {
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
