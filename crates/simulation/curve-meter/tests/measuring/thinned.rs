use std::time::{Duration, Instant};

use allsmith_curve_meter::thin;
use allsmith_simulation_state::Axis;

const MILLION: usize = 1_000_000;

/// A second of a slow wave with one narrow peak up and one down.
fn with_peaks() -> (Axis, Vec<f64>) {
    let times: Vec<f64> = (0..MILLION).map(|step| step as f64 / (MILLION - 1) as f64).collect();
    let mut values: Vec<f64> = times.iter().map(|time| (time * 7.0).sin()).collect();
    values[432_101] = 9.0;
    values[432_103] = -9.0;
    (Axis::Time(times), values)
}

fn places(axis: &Axis) -> &[f64] {
    match axis {
        Axis::Time(places) | Axis::Frequency(places) => places,
        Axis::AtRest => &[],
    }
}

#[test]
fn t_meter_07_a_thinned_curve_keeps_its_peaks_where_they_are() {
    let (axis, values) = with_peaks();
    let times = places(&axis);
    for part in [None, Some([0.25, 0.75]), Some([0.4321, 0.4322])] {
        for points in [200, 2000] {
            let start = Instant::now();
            let thinned = thin(&axis, &values, part, points).unwrap();
            assert!(start.elapsed() < Duration::from_millis(50), "{:?}", start.elapsed());
            assert!(thinned.len() <= points);
            for peak in [432_101, 432_103] {
                assert!(thinned.contains(&[times[peak], values[peak]]), "{part:?} {points}");
            }
            assert!(thinned.is_sorted_by(|a, b| a[0] < b[0]));
            let [from, to] = part.unwrap_or([0.0, 1.0]);
            assert_eq!([thinned[0][0], thinned[thinned.len() - 1][0]], [from, to]);
        }
    }
}

#[test]
fn t_meter_07_a_short_curve_stays_as_it_is() {
    let axis = Axis::Time(vec![0.0, 1.0, 3.0]);
    let values = [0.0, 2.0, 0.0];
    let of = |part| thin(&axis, &values, part, 200);
    assert_eq!(of(None).unwrap(), [[0.0, 0.0], [1.0, 2.0], [3.0, 0.0]]);
    assert_eq!(of(Some([0.5, 9.0])).unwrap(), [[0.5, 1.0], [1.0, 2.0], [3.0, 0.0]]);
    assert_eq!(of(Some([1.5, 2.0])).unwrap(), [[1.5, 1.5], [2.0, 1.0]], "between two points");
    for part in [[3.0, 4.0], [-2.0, 0.0], [2.0, 1.0]] {
        assert_eq!(of(Some(part)), None, "{part:?}");
    }
    assert_eq!(thin(&Axis::AtRest, &[1.0], None, 200), None);
}

#[test]
fn over_frequency_every_decade_gets_as_many_points() {
    let frequencies: Vec<f64> = (0..=4000).map(|step| 10f64.powf(f64::from(step) / 1000.0)).collect();
    let values: Vec<f64> = frequencies.iter().map(|frequency| -frequency).collect();
    let thinned = thin(&Axis::Frequency(frequencies), &values, None, 200).unwrap();
    let below = |end: f64| thinned.iter().filter(|point| point[0] < end).count();
    assert!((48..=52).contains(&below(10.0)) && (98..=102).contains(&below(100.0)), "{}", below(10.0));
}
