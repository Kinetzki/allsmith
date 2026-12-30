//! Loading 3D shapes one after the other. T-SOLID-04 is about those that cannot be used.

use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use allsmith_board_solid::{Height, HeightOrigin, Loading, Reason, StandIn};
use allsmith_doc_model::Transform;
use allsmith_electronics_model::{Angle, BoardId, Footprint, Ratio, testing::chip};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, PlacedState};

use crate::{
    support::{Bench, component, extent, length, model, placed},
    worker::{CRASHES, HANGS, Made},
};

/// A chip with these 3D shapes.
fn shaped(files: &[&str], x: f64, y: f64) -> PlacedFootprint {
    placed(Footprint { models: files.iter().map(|file| model(file)).collect(), ..chip("Chip") }, x, y)
}

fn unusable(file: &str, reason: &str) -> Option<StandIn> {
    Some(made_up(Reason::Unusable { file: file.into(), reason: reason.into() }))
}

/// Of a chip whose height somebody has entered.
fn made_up(reason: Reason) -> StandIn {
    StandIn { reason, height: Height { length: length(0.45), origin: HeightOrigin::Entered } }
}

/// Of a chip at 10, 10 mm.
const BOX: [[i64; 3]; 2] = [[9_200, 9_588, 1_600], [10_800, 10_412, 2_050]];
/// Of a block of 2 by 1 by 0.5 mm in the same place. It hovers a little, as KiCad has it.
const BLOCK: [[i64; 3]; 2] = [[9_000, 9_500, 1_650], [11_000, 10_500, 2_150]];

#[test]
fn t_solid_04_a_shape_that_cannot_be_used_is_a_box_with_the_reason() {
    let damaged = "the file could not be imported: ";
    let bad = [
        ("Missing.step", "its file is missing"),
        ("Damaged.step", damaged),
        ("Crashes.step", "the geometry worker crashed"),
        ("Hangs.step", "the 3D shape takes too long to read"),
    ];
    let good = ["First.step", "Last.step"];
    let files = [good[0], bad[0].0, bad[1].0, bad[2].0, bad[3].0, good[1]];
    let mut bench = Bench::with(files.map(|file| shaped(&[file], 10.0, 10.0)));
    bench.files.add(good[0], bench.block([2.0, 1.0, 0.5]));
    bench.files.add(good[1], bench.block([4.0, 1.0, 0.5]));
    bench.files.add("Damaged.step", b"ISO-10303-21;\nHEADER;\nnothing of this is a solid".to_vec());
    bench.files.add("Crashes.step", CRASHES.to_vec());
    bench.files.add("Hangs.step", HANGS.to_vec());

    for made in [
        vec![Made::Step; 5],
        // What worked the first time was kept in a faster form.
        vec![Made::Prepared, Made::Step, Made::Step, Made::Step, Made::Prepared],
    ] {
        assert_eq!(bench.load_all(), files.len());
        assert_eq!(bench.worker.made(), made);
        let board = bench.solid();
        for ((file, reason), component) in bad.iter().zip(&board.components[1..]) {
            assert_eq!(extent(component.boxes()), BOX, "{file}");
            let Some(StandIn { reason: Reason::Unusable { file: named, reason: given }, .. }) = &component.stand_in
            else {
                panic!("{file}: {:?}", component.stand_in)
            };
            assert!(named == file && given.starts_with(reason), "{named}: {given}");
        }
        for (index, width) in [(0, 2_000), (files.len() - 1, 4_000)] {
            let component = &board.components[index];
            assert_eq!(component.stand_in, None);
            let [low, high] = extent(component.bodies());
            assert_eq!((high[0] - low[0], low[2]), (width, 1_650));
        }

        // Nothing is tried again while the project is open, not even when the file is there now.
        bench.files.add("Missing.step", CRASHES.to_vec());
        assert_eq!(bench.load_all(), 0);
        assert_eq!(bench.worker.made(), []);
        assert_eq!(bench.solid().components[1].stand_in, unusable("Missing.step", "its file is missing"));
        bench.files.steps.lock().unwrap().remove("Missing.step");
        bench = bench.reopened();
    }
}

#[test]
fn t_solid_04_a_component_with_one_missing_shape_of_several_is_a_box() {
    let bench = Bench::with([shaped(&["Body.step", "Lens.step"], 10.0, 10.0), shaped(&["Body.step"], 10.0, 10.0)]);
    bench.files.add("Body.step", bench.block([2.0, 1.0, 0.5]));
    assert_eq!(bench.load_all(), 2);
    let board = bench.solid();
    assert_eq!(board.components[0].stand_in, unusable("Lens.step", "its file is missing"));
    assert_eq!(extent(board.components[0].boxes()), BOX);
    assert_eq!((board.components[1].stand_in.clone(), extent(board.components[1].bodies())), (None, BLOCK));
}

#[test]
fn components_are_boxes_until_all_their_shapes_are_loaded() {
    let bench = Bench::with([shaped(&["A.step", "B.step"], 10.0, 10.0), shaped(&["A.step"], 10.0, 10.0)]);
    bench.files.add("A.step", bench.block([2.0, 1.0, 0.5]));
    bench.files.add("B.step", bench.block([1.0, 3.0, 0.25]));
    let loading = Some(made_up(Reason::Loading));
    let stand_ins = || -> Vec<_> { bench.solid().components.iter().map(|solid| solid.stand_in.clone()).collect() };
    bench.want();
    assert_eq!(stand_ins(), [loading.clone(), loading.clone()]);
    assert_eq!(bench.shapes.load_next(), Loading::Changed { boards: vec![bench.board] });
    assert_eq!(stand_ins(), [loading, None]);
    assert_eq!(bench.shapes.load_next(), Loading::Changed { boards: vec![bench.board] });
    assert_eq!(stand_ins(), [None, None]);
    assert_eq!(bench.shapes.load_next(), Loading::Done);
    let both = extent(bench.solid().components[0].bodies());
    assert_eq!(both, [[9_000, 8_500, 1_650], [11_000, 11_500, 2_150]]);
}

/// One shape is there once, however often and under whatever name it is used.
#[test]
fn every_shape_is_loaded_once() {
    let mut components: Vec<PlacedFootprint> = (0..300).map(|_| shaped(&["Same.step"], 10.0, 10.0)).collect();
    components.push(shaped(&["Copy.step"], 10.0, 10.0));
    let mut half = chip("Chip");
    half.models = vec![model("Same.step")];
    half.models[0].scale = [Ratio::try_from(0.5).unwrap(); 3];
    components.push(placed(half, 10.0, 10.0));
    let bench = Bench::with(components);
    let block = bench.block([2.0, 1.0, 0.5]);
    bench.files.add("Same.step", block.clone());
    bench.files.add("Copy.step", block);
    assert_eq!(bench.load_all(), 3);
    assert_eq!(bench.worker.made(), [Made::Step; 2]);
    let board = bench.solid();
    let solids: Vec<_> = board.components.iter().map(|component| &component.bodies()[0].solid).collect();
    assert!(solids[1..301].iter().all(|solid| Arc::ptr_eq(solid, solids[0])));
    assert_ne!(solids[301].state, solids[0].state);
    assert_eq!(extent(board.components[301].bodies()), [[9_500, 9_750, 1_650], [10_500, 10_250, 1_900]]);
}

#[test]
fn a_prepared_form_that_is_damaged_or_gone_is_made_again() {
    let mut bench = Bench::with([shaped(&["Block.step"], 10.0, 10.0)]);
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    let forms = |bench: &Bench| bench.files.prepared.lock().unwrap().clone();
    assert_eq!((bench.load_all(), bench.worker.made()), (1, vec![Made::Step]));
    let good = forms(&bench);
    assert_eq!(good.len(), 1);
    let (name, form) = good.first_key_value().unwrap();
    let mut wrong = form.clone();
    wrong[form.len() / 2] ^= 1;
    for (damaged, made) in [
        (Some(form.clone()), vec![Made::Prepared]),
        (Some(wrong), vec![Made::Prepared, Made::Step]),
        (Some(Vec::new()), vec![Made::Prepared, Made::Step]),
        (None, vec![Made::Step]),
    ] {
        bench = bench.reopened();
        bench.files.prepared.lock().unwrap().clear();
        bench.files.prepared.lock().unwrap().extend(damaged.map(|form| (name.clone(), form)));
        assert_eq!((bench.load_all(), bench.worker.made()), (1, made));
        assert_eq!(forms(&bench), good);
        assert_eq!(extent(bench.solid().components[0].bodies()), BLOCK);
    }
}

#[test]
fn shapes_get_their_turn_in_the_order_of_the_components() {
    let bench = Bench::with([]);
    let [first, second, third] = ["1.step", "2.step", "3.step"].map(|file| Arc::new(shaped(&[file], 10.0, 10.0)));
    let empty = Arc::new(PlacedFootprint { is_fitted: false, ..shaped(&["4.step"], 10.0, 10.0) });
    let (one, other) = (BoardId::new(), BoardId::new());
    let changed = |boards: &[BoardId]| Loading::Changed { boards: boards.to_vec() };
    let shapes = &bench.shapes;
    shapes.want([(one, &[second.clone(), empty, first.clone()][..]), (other, &[third, second.clone()])]);
    // `2.step` is on both boards.
    assert_eq!(shapes.load_next(), changed(&[one, other]));
    // Now `one` shows nothing with a 3D shape, so `1.step` waits no longer.
    shapes.want([(one, &[][..]), (other, &[second])]);
    assert_eq!(shapes.load_next(), Loading::Done);
    shapes.want([(one, &[first][..])]);
    assert_eq!((shapes.load_next(), shapes.load_next()), (changed(&[one]), Loading::Done));
}

#[test]
fn shapes_wait_until_a_worker_can_be_started() {
    let bench = Bench::with([shaped(&["Block.step"], 10.0, 10.0)]);
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    bench.want();
    bench.worker.fail(Some(KernelError::Unavailable { reason: "no such file".into() }));
    for _ in 0..2 {
        assert_eq!(bench.shapes.load_next(), Loading::Postponed { reason: "no such file".into() });
        assert_eq!(bench.solid().components[0].stand_in, Some(made_up(Reason::Loading)));
    }
    bench.worker.fail(None);
    assert_eq!(bench.shapes.load_next(), Loading::Changed { boards: vec![bench.board] });
    assert_eq!(bench.solid().components[0].stand_in, None);
}

#[test]
fn whoever_needs_all_shapes_waits_for_them_but_not_for_ever() {
    let bench = Bench::with([shaped(&["A.step"], 10.0, 10.0), shaped(&["B.step"], 10.0, 10.0)]);
    let soon = || Instant::now() + Duration::from_millis(20);
    assert!(bench.shapes.wait(soon()), "nothing is wanted yet");
    bench.want();
    assert!(!bench.shapes.wait(soon()), "nobody loads");
    assert!(!bench.shapes.wait(Instant::now()), "the time is over");
    thread::scope(|scope| {
        let waiting = scope.spawn(|| bench.shapes.wait(Instant::now() + Duration::from_secs(60)));
        assert_eq!(bench.shapes.load_next(), Loading::Changed { boards: vec![bench.board] });
        assert!(!waiting.is_finished(), "one is still missing");
        assert_eq!(bench.shapes.load_next(), Loading::Changed { boards: vec![bench.board] });
        assert!(waiting.join().unwrap());
    });
}

/// 100 different shapes, as in one request for a sheet, an export or a check.
#[test]
#[ignore = "slow"]
fn everything_that_a_worker_lost_comes_back() {
    let scaled = |index: i64| {
        let mut footprint = chip("Chip");
        footprint.models = vec![model("Block.step")];
        footprint.models[0].scale = [Ratio::ONE, Ratio::ONE, Ratio::try_from(1.0 + index as f64 / 100.0).unwrap()];
        placed(footprint, 10.0, 10.0)
    };
    let boxed = Footprint { height: Some(length(3.0)), ..chip("Chip") };
    let bench = Bench::with((0..100).map(scaled).chain([placed(boxed, 20.0, 10.0)]));
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    assert_eq!(bench.load_all(), 100);
    let board = bench.solid();
    let bodies = board.components.iter().flat_map(|component| component.bodies());
    let bodies = bodies.map(|body| (body.solid.state, body.transform));
    let items: Vec<PlacedState> = bodies
        .chain([(board.plate.solid.state, Transform::IDENTITY)])
        .map(|(state, transform)| PlacedState { name: String::new(), state, transform })
        .collect();
    let needed: Vec<_> = items.iter().map(|item| item.state).collect();
    let ask = || {
        let groups = (0..items.len() as u32).map(|index| u32::from(index == 101)).collect();
        bench.worker.call(KernelRequest::Interference { items: items.clone(), groups, gap: 0.0, from: 0 })
    };
    bench.worker.restart();
    assert_eq!(ask(), Err(KernelError::UnknownState));
    board.restore(&needed, &bench.shapes).unwrap();
    // Components stand on the plate or a little above it.
    assert_eq!(ask(), Ok(KernelResponse::Overlaps { found: Vec::new(), near: Vec::new(), next: None }));

    // Only what is asked for comes back.
    bench.worker.restart();
    bench.worker.made();
    board.restore(&needed[..1], &bench.shapes).unwrap();
    assert_eq!(bench.worker.made(), [Made::Prepared]);
}

#[test]
fn a_file_that_changed_meanwhile_does_not_pass_as_the_old_shape() {
    let bench = Bench::with([shaped(&["Block.step"], 10.0, 10.0)]);
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    bench.load_all();
    let board = bench.solid();
    let states = [board.components[0].bodies()[0].solid.state];
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.75]));
    // As long as the worker holds the shape, nothing is missing.
    assert_eq!(board.restore(&states, &bench.shapes), Ok(()));
    bench.worker.restart();
    let reason = "Block.step: its file has changed since it was loaded".to_owned();
    assert_eq!(board.restore(&states, &bench.shapes), Err(KernelError::ImportFailed { reason }));
}

#[test]
fn sheets_show_the_box_around_a_shape() {
    let mut footprint = chip("Chip");
    footprint.models = vec![model("Block.step")];
    footprint.models[0].offset = [length(1.0), length(2.0), length(3.0)];
    let turned =
        |degrees| PlacedFootprint { angle: Angle::from_degrees(degrees), ..placed(footprint.clone(), 10.0, 10.0) };
    let bench = Bench::with([turned(0), turned(30), turned(90)]);
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    bench.load_all();
    let board = bench.solid();
    for placed in &bench.footprints {
        let component = component(&board, placed);
        assert_eq!(extent(component.boxes()), extent(component.bodies()), "{:?}", placed.angle);
        assert_ne!(component.boxes()[0].solid.state, component.bodies()[0].solid.state);
    }
    // The gap that KiCad leaves is above the offset.
    assert_eq!(extent(board.components[0].boxes()), [[10_000, 11_500, 4_650], [12_000, 12_500, 5_150]]);
}
