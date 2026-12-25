use std::f64::consts::TAU;

use allsmith_electronics_model::{MAX_DEVIATION, turn_inside, turn_outside};

/// Straight pieces are cut in equal parts, so the last one is never longer than the others.
fn piece(turn: f64, largest: f64) -> f64 {
    turn / (turn / largest).ceil()
}

#[test]
fn t_curve_01_straight_pieces_stay_within_5_um_of_a_curve() {
    for radius in [1_000.0, 100_000.0, 500_000_000.0] {
        for turn in [TAU, 0.01] {
            let half = piece(turn, turn_inside(radius, MAX_DEVIATION)) / 2.0;
            let inside = radius - radius * half.cos();
            let half = piece(turn, turn_outside(radius, MAX_DEVIATION)) / 2.0;
            let outside = radius / half.cos() - radius;
            for deviation in [inside, outside] {
                assert!((0.0..=MAX_DEVIATION).contains(&deviation), "{deviation} nm at {radius} nm over {turn}");
            }
        }
    }
}

#[test]
fn t_curve_01_no_more_pieces_are_used_than_needed() {
    for radius in [100_000.0, 500_000_000.0] {
        let largest = [turn_inside(radius, MAX_DEVIATION), turn_outside(radius, MAX_DEVIATION)];
        let [inside, outside] = largest.map(|turn| (turn / 2.0).cos());
        for deviation in [radius - radius * inside, radius / outside - radius] {
            assert!((deviation - MAX_DEVIATION).abs() < 0.01, "{deviation} nm at {radius} nm");
        }
    }
}

/// Where both rules leave nothing to choose, a circle still has corners on all sides.
#[test]
fn a_circle_smaller_than_the_deviation_keeps_eight_corners() {
    assert_eq!(TAU / turn_inside(MAX_DEVIATION / 2.0, MAX_DEVIATION), 8.0);
}
