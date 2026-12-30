//! T-SOLID-12: 3D shapes that somebody has chosen, beside those that KiCad has. They are read before they are on a
//! footprint.

use std::sync::Arc;

use allsmith_board_solid::{Reason, StandIn};
use allsmith_electronics_model::{ComponentModel, Footprint, Length, ShapeOrigin, testing::chip};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_kernel_proto::KernelError;

use crate::{
    support::{Bench, Files, extent, length, model, placed},
    worker::{CRASHES, HANGS, Made},
};

/// It stands 5 mm to the right of the middle.
fn chosen(file: &str) -> ComponentModel {
    let origin = ShapeOrigin::File { source: String::new(), license: String::new() };
    ComponentModel { origin: Some(origin), offset: [length(5.0), Length::ZERO, Length::ZERO], ..model(file) }
}

fn chip_with(models: &[ComponentModel]) -> PlacedFootprint {
    placed(Footprint { models: models.to_vec(), ..chip("Chip") }, 10.0, 10.0)
}

/// Of a chosen block of 2 by 1 by 0.5 mm on a chip at 10, 10 mm.
const BLOCK: [[i64; 3]; 2] = [[14_000, 9_500, 1_650], [16_000, 10_500, 2_150]];

#[test]
fn t_solid_12_a_shape_that_kicad_does_not_have_does_not_hide_the_chosen_one() {
    for models in [[model("Gone.step"), chosen("Own.step")], [chosen("Own.step"), model("Gone.step")]] {
        let bench = Bench::with([chip_with(&models)]);
        bench.files.add("Own.step", bench.block([2.0, 1.0, 0.5]));
        bench.want();
        assert!(matches!(bench.solid().components[0].stand_in, Some(StandIn { reason: Reason::Loading, .. })));
        assert_eq!(bench.load_all(), 2);
        let component = &bench.solid().components[0];
        assert_eq!((component.stand_in.clone(), component.bodies().len()), (None, 1));
        assert_eq!([component.bodies(), component.boxes()].map(extent), [BLOCK; 2]);
    }
}

#[test]
fn t_solid_12_a_chosen_shape_stands_beside_the_one_that_kicad_has() {
    let bench = Bench::with([chip_with(&[model("Body.step"), chosen("Own.step")])]);
    bench.files.add("Body.step", bench.block([1.0, 1.0, 1.0]));
    bench.files.add("Own.step", bench.block([2.0, 1.0, 0.5]));
    assert_eq!(bench.load_all(), 2);
    let component = &bench.solid().components[0];
    assert_eq!(component.bodies().len(), 2);
    assert_eq!(extent(&component.bodies()[1..]), BLOCK);
}

#[test]
fn t_solid_12_a_chosen_shape_that_is_gone_is_told() {
    let bench = Bench::with([chip_with(&[model("Body.step"), chosen("Own.step")])]);
    bench.files.add("Body.step", bench.block([1.0, 1.0, 1.0]));
    assert_eq!(bench.load_all(), 2);
    let stand_in = bench.solid().components[0].stand_in.clone().unwrap();
    let reason = Reason::Unusable { file: "Own.step".into(), reason: "its file is missing".into() };
    assert_eq!(stand_in.reason, reason);
}

#[test]
fn what_was_read_beforehand_is_there_for_the_component_that_uses_it() {
    let bench = Bench::with([chip_with(&[chosen("New.step")])]);
    let outside = Files::default();
    let block = bench.block([2.0, 1.0, 0.5]);
    outside.add("New.step", block.clone());
    let picture = bench.shapes.read(&chosen("New.step"), &outside).unwrap();
    assert_eq!((bench.worker.made(), outside.prepared.lock().unwrap().len()), (vec![Made::Step], 1));
    assert!(bench.files.prepared.lock().unwrap().is_empty(), "the project does not have the file yet");

    assert_eq!(bench.load_all(), 0);
    let component = &bench.solid().components[0];
    assert_eq!((component.stand_in.clone(), extent(component.bodies())), (None, BLOCK));
    assert!(Arc::ptr_eq(&component.bodies()[0].solid.shape, &picture));

    outside.add("Same.step", block);
    let same = bench.shapes.read(&model("Same.step"), &outside).unwrap();
    assert!(Arc::ptr_eq(&same, &picture));
    assert_eq!(bench.worker.made(), [], "nothing is read twice");
}

#[test]
fn what_cannot_be_read_beforehand_is_refused_and_not_remembered() {
    let (bench, outside) = (Bench::with([]), Files::default());
    let read = || bench.shapes.read(&chosen("New.step"), &outside).map(drop);
    let missing = KernelError::ImportFailed { reason: "its file is missing".into() };
    assert_eq!(read(), Err(missing));
    for (file, expected) in [(CRASHES, KernelError::Crash), (HANGS, KernelError::Timeout)] {
        outside.add("New.step", file.to_vec());
        assert_eq!(read(), Err(expected));
    }
    outside.add("New.step", b"no STEP file at all".to_vec());
    assert!(matches!(read(), Err(KernelError::ImportFailed { .. })));
    outside.add("New.step", bench.block([2.0, 1.0, 0.5]));
    assert_eq!(read(), Ok(()));
}
