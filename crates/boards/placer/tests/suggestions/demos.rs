//! T-PLACE-02 with boards of KiCad: all components are taken off and suggested anew.

use std::{collections::BTreeSet, convert::Infallible, fs, sync::Arc};

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{ElectronicsState, SolveSketch, adopt, update};
use allsmith_electronics_model::{Angle, Board, Circuit, Placement, Point};
use allsmith_electronics_state::{BoardState, FootprintOwner, PlacedFootprint};
use allsmith_kicad_format::{
    read_project,
    testing::{kicad, no_models},
};
use allsmith_placer::{Suggestion, suggest};

use crate::bench::{applied, open_length, problems, room};

const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

/// The board as it was made, without tracks, and its circuit.
fn demo(folder: &str, name: &str) -> (Arc<Circuit>, BoardState) {
    let folder_of_all = kicad().join("share/kicad/demos").join(folder);
    let read = |path: &str| Ok::<_, Infallible>(fs::read(folder_of_all.join(path)).ok());
    let read = read_project(name, &read, &no_models).expect("KiCad's own boards can be read").item;
    let mut project = Project::new("Demo");
    project.symbols = read.symbols.into_iter().map(Arc::new).collect();
    project.footprints = read.footprints.into_iter().map(Arc::new).collect();
    let circuit = Arc::new(read.circuit.expect("the project has a circuit"));
    let symbols = project.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
    let board = read.board.expect("the project has a board");
    let (board, _) = adopt(&board, &read.pads, &circuit, &symbols).expect("the board fits the circuit");
    let bare = Board { tracks: Vec::new(), vias: Vec::new(), areas: Vec::new(), ..board };
    let id = bare.id;
    project.circuits.push(Arc::clone(&circuit));
    project.boards.push(Arc::new(bare));
    let electronics = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let mut state = BoardState::clone(electronics.boards[&id].state());
    // What is new in the circuit has no place that could be compared.
    state.footprints.retain(|placed| placed.is_placed);
    for placed in &mut state.footprints {
        Arc::make_mut(placed).is_locked = false;
    }
    (circuit, state)
}

fn is_component(placed: &PlacedFootprint) -> bool {
    matches!(placed.owner, FootprintOwner::Component(_))
}

fn without_places(state: &BoardState) -> BoardState {
    let mut state = state.clone();
    for placed in state.footprints.iter_mut().filter(|placed| is_component(placed)) {
        Arc::make_mut(placed).is_placed = false;
    }
    state
}

/// Anywhere on the board, the large ones first, each at the first place where it lies on no other one.
fn at_random(state: &BoardState) -> BoardState {
    let whole = state.footprints.iter().map(|placed| room(placed)).reduce(|a, b| a.and(b)).unwrap();
    let mut placed_at = Suggestion { placements: Vec::new(), without_room: Vec::new() };
    let mut order: Vec<&Arc<PlacedFootprint>> = state.footprints.iter().filter(|placed| is_component(placed)).collect();
    order.sort_by_key(|placed| -(room(placed).width() * (room(placed).height() / 1000)));
    let staying = state.footprints.iter().filter(|placed| !is_component(placed));
    let mut taken: Vec<_> = staying.map(|placed| room(placed)).collect();
    let mut seed = 1_u64;
    let mut next = |most: i64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as i64 % most
    };
    for placed in order {
        let FootprintOwner::Component(component) = placed.owner else { continue };
        for _ in 0..100_000 {
            let at = Point::nm(whole.min.x + next(whole.width()), whole.min.y + next(whole.height()));
            let angle = Angle::from_degrees(90 * next(4) as i32);
            let tried = room(&PlacedFootprint { at, angle, ..PlacedFootprint::clone(placed) });
            if whole.and(tried) == whole && !taken.iter().any(|other| other.overlaps(&tried)) {
                taken.push(tried);
                let (side, locked) = (placed.side, false);
                let texts = (placed.reference_place, placed.value_place);
                let (reference_text, value_text) = texts;
                placed_at.placements.push(Placement { component, at, angle, side, locked, reference_text, value_text });
                break;
            }
        }
    }
    applied(state, &placed_at)
}

fn judge(folder: &str, name: &str, least: usize) {
    let (circuit, original) = demo(folder, name);
    let empty = without_places(&original);
    let suggestion = suggest(&empty, Some(&circuit), None);
    assert!(suggestion.placements.len() >= least, "{name} has {} components", suggestion.placements.len());
    assert_eq!(suggestion.without_room, [], "{name}");
    let after = applied(&empty, &suggestion);
    let [found, known] = [problems(&after), problems_within(&original)].map(BTreeSet::from_iter);
    assert_eq!(found, known, "{name}");
    let [suggested, original, random] = [&after, &original, &at_random(&original)].map(open_length);
    println!("{name}: {suggested:.0} mm open, {original:.0} mm as it was made, {random:.0} mm at random");
    assert!(suggested < 2.0 * original, "{name}: {suggested} and {original}");
    assert!(suggested < random / 1.5, "{name}: {suggested} and {random}");
}

/// What is wrong with the footprints themselves, wherever they stand.
fn problems_within(original: &BoardState) -> Vec<String> {
    let mut alone = Vec::new();
    for placed in &original.footprints {
        let mut state = original.clone();
        state.footprints = vec![Arc::clone(placed)];
        alone.extend(problems(&state));
    }
    alone
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_place_02_an_amplifier_of_kicad() {
    judge("ecc83", "ecc83-pp", 10);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_place_02_a_programmer_of_kicad() {
    judge("pic_programmer", "pic_programmer", 50);
}
