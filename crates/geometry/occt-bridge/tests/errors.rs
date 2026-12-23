#[allow(dead_code)]
mod shapes;

use allsmith_occt_bridge::{
    BooleanKind, PlacedShape, boolean, extrude, fillet, profile, read_step, sweep, transformed, write_step,
};
use shapes::{GROUND, IDENTITY, assert_volume, block, polygon, volume};

fn assert_still_works() {
    assert_volume(&block(1.0, 2.0, 3.0).shape, 6.0);
}

#[test]
fn t_occt_01_an_oversized_fillet_is_an_error_and_the_process_lives_on() {
    let block = block(10.0, 20.0, 30.0).shape;
    assert_volume(&block, 6000.0);
    assert_eq!((block.faces().unwrap().len(), block.edges().unwrap().len()), (6, 12));

    let is_vertical = |d: [f64; 3]| d[2].abs() > 0.9;
    let edge = block.edges().unwrap().iter().position(|edge| is_vertical(edge.direction)).unwrap() as u32;
    let error = fillet(&block, &[edge], 50.0).err().expect("a 50 mm fillet cannot fit a 10 mm block");
    assert!(!error.to_string().is_empty());
    assert_still_works();

    // A fillet of radius r removes (1 - pi/4) r^2 per millimetre of edge.
    let expected = 6000.0 - (1.0 - std::f64::consts::FRAC_PI_4) * 4.0 * 30.0;
    let rounded = fillet(&block, &[edge], 2.0).unwrap().shape;
    assert_volume(&rounded, expected);

    let step = write_step(&[PlacedShape { shape: rounded, name: "Block".into(), matrix: IDENTITY }]).unwrap();
    let text = String::from_utf8_lossy(&step);
    assert!(text.starts_with("ISO-10303-21;") && text.contains("'Block'"), "{}", &text[..200]);
    let back = read_step(&step).unwrap();
    assert_eq!((back.solids.len(), back.left_out), (1, 0));
    assert_volume(&back.solids[0], expected);
}

#[test]
fn t_occt_01_calls_on_an_empty_shape_are_errors() {
    let nothing = profile(&GROUND, &[]).unwrap().shape;
    let block = block(1.0, 1.0, 1.0).shape;
    let union = BooleanKind::Union;
    let calls = [
        ("boolean on nothing", boolean(&nothing, std::slice::from_ref(&block), union).err()),
        ("boolean without a tool", boolean(&block, &[], union).err()),
        ("extrude", extrude(&nothing, [0.0, 0.0, 1.0]).err()),
        ("extrude by nothing", extrude(&nothing, [0.0; 3]).err()),
        ("sweep", sweep(&nothing, &nothing).err()),
        ("missing edge", fillet(&block, &[99], 0.1).err()),
        ("scaling", transformed(&block, &[0.0; 12]).err()),
        ("garbage", read_step(b"no STEP file").err()),
    ];
    for (name, error) in calls {
        assert!(error.is_some(), "{name} must fail");
    }
    assert_still_works();
}

#[test]
fn t_occt_02_an_invalid_result_is_an_error() {
    let bow_tie = polygon(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]]);
    let error = profile(&GROUND, &[bow_tie]).err().expect("a profile that crosses itself bounds no area");
    assert_eq!(error.to_string(), "the profile crosses itself");
    assert_still_works();
    assert!(volume(&block(1.0, 1.0, 1.0).shape) > 0.0);
}
