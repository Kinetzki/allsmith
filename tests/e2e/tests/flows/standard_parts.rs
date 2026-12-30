//! Standard parts with the real geometry.

use std::f64::consts::PI;

use allsmith_session::{Actor, HostMode, StandardKind, StandardPartRequest};

use crate::support::*;

const SIZES: [&str; 9] = ["M1.6", "M2", "M2.5", "M3", "M4", "M5", "M6", "M8", "M10"];

fn wish(kind: StandardKind, size: &str, length: Option<f64>) -> StandardPartRequest {
    StandardPartRequest { actor: Actor::User, base_revision: None, kind, size: size.to_owned(), length }
}

fn round(diameter: f64, height: f64) -> f64 {
    PI / 4.0 * diameter * diameter * height
}

fn hexagonal(across: f64, height: f64) -> f64 {
    3.0_f64.sqrt() / 2.0 * across * across * height
}

/// Volumes and heights are worked out by hand from the numbers of the norms for M3.
#[test]
#[ignore = "slow"]
fn t_template_01_standard_parts_are_one_solid_body_with_the_sizes_of_the_norm() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    // A cone from 3 to 6.72 mm whose middle is the shank.
    let (narrow, wide) = (1.5_f64, 3.36_f64);
    let cone = PI * 1.86 / 3.0 * (wide * wide + wide * narrow + narrow * narrow) - round(3.0, 1.86);
    // A slice of a ball, 5.7 mm wide at the bottom and 2.6 mm on top.
    let dome = PI * 1.65 / 6.0 * (3.0 * 2.85 * 2.85 + 3.0 * 1.3 * 1.3 + 1.65 * 1.65);
    let shank = round(3.0, 10.0);
    use StandardKind::*;
    for (kind, length, bottom, top, half_width, volume) in [
        (CapScrew, Some(10.0), -10.0, 3.0, 2.84, shank + round(5.68, 3.0) - hexagonal(2.5, 1.3)),
        (ButtonHeadScrew, Some(10.0), -10.0, 1.65, 2.85, shank + dome - hexagonal(2.0, 1.04)),
        (CountersunkScrew, Some(10.0), -10.0, 0.0, 3.36, shank + cone - hexagonal(2.0, 1.1)),
        (HexagonScrew, Some(10.0), -10.0, 2.2, 2.75, shank + hexagonal(5.5, 2.2)),
        (Nut, None, 0.0, 2.4, 2.75, hexagonal(5.5, 2.4) - round(3.0, 2.4)),
        (Washer, None, 0.0, 0.5, 3.5, round(7.0, 0.5) - round(3.2, 0.5)),
        (Insert, None, -5.7, 0.0, 2.3, round(4.6, 5.7) - round(3.0, 5.7)),
        (Standoff, Some(12.0), 0.0, 12.0, 2.75, hexagonal(5.5, 12.0) - round(3.0, 12.0)),
    ] {
        let made = session.add_standard_part(wish(kind, "M3", length)).unwrap();
        assert_eq!(made.outcome.failures, [], "{kind:?}");
        let body = body(&session, made.part);
        let close = |a: f64, b: f64, by: f64| (a - b).abs() < by;
        assert!(close(body.bounds_min[2], bottom, 1e-6), "{kind:?} begins at {}", body.bounds_min[2]);
        assert!(close(body.bounds_max[2], top, 1e-6), "{kind:?} ends at {}", body.bounds_max[2]);
        assert!(close(body.bounds_max[0], half_width, 1e-6), "{kind:?} is {} wide", body.bounds_max[0]);
        assert!(close(body.volume, volume, 1e-6 * volume), "{kind:?} has {} mm³ instead of {volume}", body.volume);
    }
}

#[test]
#[ignore = "slow"]
fn t_template_01_every_standard_part_in_every_size_is_built() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let mut made = 0;
    for kind in StandardKind::ALL {
        for size in SIZES {
            let length = kind.has_length().then_some(20.0);
            let Ok(part) = session.add_standard_part(wish(kind, size, length)) else { continue };
            assert_eq!(part.outcome.failures, [], "{kind:?} {size}");
            assert!(body(&session, part.part).volume > 0.5, "{kind:?} {size}");
            made += 1;
        }
    }
    assert_eq!(made, 4 * 9 + 6 + 8 + 6 + 6);
}
