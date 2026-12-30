//! T-BODY-06: the footprints of the library that ships with allsmith.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use allsmith_electronics_model::Footprint;
use allsmith_part_library::{KicadShapes, PartKind, PartLibrary, PartSource, Places, Query};
use allsmith_stand_in::body;

use crate::support::{COURTYARD, drawn, extent, rectangle};

/// All that name a 3D shape. KiCad has about half of these shapes.
fn footprints() -> Vec<Footprint> {
    let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.deps/library/kicad.parts");
    assert!(shipped.is_file(), "{} is missing, scripts/fetch-libraries.ps1 gets it", shipped.display());
    let library = PartLibrary::new(Places { shipped, own: None, shapes: KicadShapes::installed_in(Vec::new()) });
    let page = |page| {
        let query = Query { kind: PartKind::Footprint, text: String::new(), page };
        library.search(&query).expect("the library can be searched").entries
    };
    let entries = (0..).map(page).take_while(|entries| !entries.is_empty()).flatten();
    let read = |name| library.footprint(&name).expect("the library is whole");
    entries.map(|entry| read(entry.name)).filter(|footprint| !footprint.models.is_empty()).collect()
}

/// KiCad has the shapes of half of these parts. Of the other half 95 % have the drawn outline if 97.5 % of all have it.
#[test]
#[ignore = "slow"]
fn t_body_06_nearly_all_parts_get_the_outline_that_is_drawn() {
    let footprints = footprints();
    let started = Instant::now();
    let bodies = footprints.iter().filter_map(body).count();
    let took = started.elapsed();
    // Without an outline of its own a part would get this courtyard.
    let wide = drawn(COURTYARD, [rectangle([-900_000, -900_000], [900_000, 900_000])]);
    let is_drawn = |footprint: &&Footprint| {
        let own = footprint.drawings.iter().filter(|drawing| drawing.layer != COURTYARD).cloned();
        let marked = Footprint { drawings: own.chain(wide.iter().cloned()).collect(), ..Footprint::clone(footprint) };
        body(&marked).is_some_and(|body| extent(&body.block.outline)[1][0] < 900_000)
    };
    let drawn = footprints.iter().filter(is_drawn).count();
    println!("{drawn} of {bodies} bodies of {} parts are drawn, in {took:?}", footprints.len());
    assert!(footprints.len() > 14_000 && bodies * 1_000 >= footprints.len() * 990, "{bodies} of {}", footprints.len());
    assert!(drawn * 1_000 >= bodies * 975, "{drawn} of {bodies}");
    assert!(took < Duration::from_secs(10), "{took:?}");
}
