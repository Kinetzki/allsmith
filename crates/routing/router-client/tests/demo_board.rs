//! T-ROUTER-01: the real router and a demo board of KiCad, from the board to the checked result.

use std::{collections::BTreeMap, convert::Infallible, fs, sync::Arc, time::Duration};

use allsmith_board_checker::check_new;
use allsmith_doc_model::Project;
use allsmith_electronics_builder::{BoardVersion, ElectronicsState, SolveSketch, update};
use allsmith_electronics_model::{Track, Via};
use allsmith_kicad_format::{
    read_project,
    testing::{kicad, no_models},
};
use allsmith_router_client::{Limits, Router, RouterProgram, Stop, Task};
use allsmith_specctra::{read, write};

const TIME: Duration = Duration::from_secs(10);
/// The board has an outline of its own.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

/// 114 components with 327 pads, without the tracks that it has in the demo.
fn mixer() -> Arc<BoardVersion> {
    let folder = kicad().join("share/kicad/demos/multichannel");
    // Without its schematics, the nets are those of the pads.
    let file = |name: &str| {
        let is_wanted = [".kicad_pcb", ".kicad_pro"].iter().any(|ending| name.ends_with(ending));
        Ok::<_, Infallible>(is_wanted.then(|| fs::read(folder.join(name)).ok()).flatten())
    };
    let kicad = read_project("multichannel_mixer", &file, &no_models).unwrap().item;
    let mut board = kicad.board.unwrap();
    board.tracks.clear();
    board.vias.clear();
    let project = Project {
        footprints: kicad.footprints.into_iter().map(Arc::new).collect(),
        boards: vec![Arc::new(board)],
        ..Project::new("Mixer")
    };
    let electronics = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let version = electronics.boards.into_values().next().unwrap();
    version.settle(&|| true).unwrap();
    version
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_router_01_the_second_round_goes_on_from_the_first() {
    let mixer = mixer();
    let (state, copper) = (mixer.state(), mixer.copper());
    let input = write(state, &copper, None).unwrap();
    let minimum = &state.board.rules.minimum;
    let limits = Limits {
        narrowest_track: minimum.track_width.nm(),
        copper_to_hole: minimum.copper_to_hole.nm(),
        hole_to_hole: minimum.hole_to_hole.nm(),
    };
    let (router, stop) = (RouterProgram::beside_current_exe().unwrap(), Stop::default());
    let task = Task { board: &input.file, limits };
    let first = router.round(&task, None, TIME, &stop).unwrap();
    let second = router.round(&task, Some(&first.result), TIME, &stop).unwrap();
    println!("open: {}, {} after {}, {} after {}", input.open, first.open, first.passes, second.open, second.passes);
    assert!(first.open < input.open / 2 && second.open <= first.open);

    let laid = [&first, &second].map(|round| read(&round.result, &input.names).unwrap());
    for (number, laid) in laid.iter().enumerate() {
        let tracks: Vec<Arc<Track>> = laid.tracks.iter().cloned().map(Arc::new).collect();
        let vias: Vec<Arc<Via>> = laid.vias.iter().cloned().map(Arc::new).collect();
        let mut found = BTreeMap::new();
        for problem in check_new(state, &copper, &tracks, &vias) {
            let (count, example) = found.entry(format!("{:?}", problem.rule)).or_insert((0, problem.text));
            *count += 1;
            let _ = example;
        }
        println!("round {}: {} tracks, {} vias, {found:#?}", number + 1, tracks.len(), vias.len());
    }
    let place = |track: &Track| (track.layer, track.from, track.to);
    let kept = laid[0].tracks.iter().filter(|track| laid[1].tracks.iter().any(|later| place(later) == place(track)));
    println!("kept {} of {}", kept.count(), laid[0].tracks.len());
}
