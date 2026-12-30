//! T-FASTEN-01: the numbers of the table fit together, and the window has the same ones.

use std::{fs, path::Path};

use allsmith_fasteners::{
    ButtonHead, SIZES, ScrewFit, ScrewHead, ScrewHole, ScrewSize, SocketHead, StandardKind, hole, holes,
};
use serde_json::json;

fn m(name: &str) -> &'static ScrewSize {
    ScrewSize::named(name).unwrap()
}

#[test]
fn t_fasten_01_holes_grow_from_the_thread_to_a_coarse_fit() {
    for size in &SIZES {
        let ScrewSize { name, diameter, pitch, holes, .. } = *size;
        assert_eq!(name, format!("M{diameter}"));
        assert!(holes.thread < diameter && diameter < holes.fine, "{name}");
        assert!(holes.fine < holes.medium && holes.medium < holes.coarse, "{name}");
        assert!((diameter - pitch - holes.thread).abs() <= 0.051, "{name}: a thread leaves its core");
    }
    let grow = |number: fn(&ScrewSize) -> f64| SIZES.windows(2).all(|pair| number(&pair[0]) < number(&pair[1]));
    assert!(grow(|size| size.diameter) && grow(|size| size.pitch) && grow(|size| size.holes.medium));
}

#[test]
fn t_fasten_01_heads_fit_into_their_counterbores_and_washers_around_their_screws() {
    for size in &SIZES {
        let ScrewSize { name, diameter, cap, button, hexagon, nut, washer, counterbore, .. } = *size;
        for head in [Some(cap), button.map(|button| button.head)].into_iter().flatten() {
            assert!(head.diameter > diameter && head.diameter < counterbore.diameter, "{name}");
            assert!(head.height < counterbore.depth && head.socket_depth < head.height, "{name}");
            assert!(head.socket < diameter, "{name}: the key is thinner than the screw");
        }
        assert_eq!(cap.height, diameter, "{name}");
        if let Some(ButtonHead { head, flat }) = button {
            let corners = head.socket * 2.0 / 3.0_f64.sqrt();
            assert!(corners < flat && flat < head.diameter, "{name}: the hexagon ends in the flat");
        }
        assert_eq!(hexagon.width, nut.width, "{name}");
        assert!(nut.width > diameter && nut.height > diameter / 2.0 && nut.height < diameter, "{name}");
        assert!(diameter < washer.hole && washer.hole < nut.width && nut.width < washer.diameter, "{name}");
        assert!(counterbore.diameter <= washer.diameter, "{name}: the counterbore is one without a washer");
    }
}

#[test]
fn t_fasten_01_countersunk_heads_are_cones_of_90_degrees_that_fit_into_their_countersinks() {
    for size in &SIZES {
        let ScrewSize { name, diameter, countersunk, countersink, .. } = *size;
        assert_eq!(countersunk.is_some(), countersink.is_some(), "{name}");
        let (Some(head), Some(countersink)) = (countersunk, countersink) else { continue };
        assert!((head.diameter - diameter - 2.0 * head.height).abs() < 0.011, "{name}");
        assert!(head.diameter < countersink && countersink < head.diameter + 0.5, "{name}");
        assert!(head.socket_depth < head.height, "{name}");
    }
}

#[test]
fn t_fasten_01_an_insert_is_wider_than_its_hole_and_holds_the_screw() {
    for size in &SIZES {
        let ScrewSize { name, diameter, insert, standoff, nut, .. } = *size;
        if let Some(insert) = insert {
            assert!(diameter < insert.hole && insert.hole < insert.diameter, "{name}");
            assert!(insert.wall < insert.hole && insert.length > diameter, "{name}");
        }
        assert!(standoff.is_none_or(|width| width == nut.width), "{name}");
    }
}

#[test]
fn t_fasten_01_what_the_norms_do_not_have_is_missing() {
    let made = |kind: StandardKind| -> Vec<&str> {
        SIZES.iter().filter(|size| kind.is_made_in(size)).map(|size| size.name).collect()
    };
    let all = ["M1.6", "M2", "M2.5", "M3", "M4", "M5", "M6", "M8", "M10"];
    for kind in [StandardKind::CapScrew, StandardKind::HexagonScrew, StandardKind::Nut, StandardKind::Washer] {
        assert_eq!(made(kind), all);
    }
    assert_eq!(made(StandardKind::ButtonHeadScrew), all[3..]);
    assert_eq!(made(StandardKind::CountersunkScrew), all[1..]);
    assert_eq!(made(StandardKind::Insert), all[1..7]);
    assert_eq!(made(StandardKind::Standoff), all[1..7]);

    assert_eq!(hole(m("M8"), ScrewFit::Insert, ScrewHead::None), None);
    assert_eq!(hole(m("M1.6"), ScrewFit::Medium, ScrewHead::Countersunk), None);
    assert_eq!(hole(m("M3"), ScrewFit::Thread, ScrewHead::Cap), None);
}

#[test]
fn t_fasten_01_a_size_is_found_however_it_is_written() {
    assert_eq!(m("M3").thread(), "M3x0.5");
    assert_eq!(m(" m2.5 ").thread(), "M2.5x0.45");
    for unknown in ["M7", "3", "", "M 3", "M3x0.5"] {
        assert_eq!(ScrewSize::named(unknown), None, "{unknown}");
    }
}

#[test]
fn t_fasten_01_lengths_are_offered_as_in_the_norms() {
    let lengths = |kind: StandardKind, size| kind.usual_lengths(m(size));
    assert_eq!(lengths(StandardKind::CapScrew, "M3"), [5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0, 30.0]);
    assert_eq!(lengths(StandardKind::CapScrew, "M10")[..2], [16.0, 18.0]);
    assert_eq!(lengths(StandardKind::Standoff, "M10").last(), Some(&100.0));
    for kind in StandardKind::ALL {
        assert_eq!(kind.has_length(), !lengths(kind, "M4").is_empty(), "{kind:?}");
    }
}

#[test]
fn t_fasten_01_no_two_holes_have_the_same_numbers() {
    let all: Vec<_> = holes().collect();
    // Three fits with each head, without the cone of M1.6, a thread for each size, and six inserts.
    assert_eq!(all.len(), 9 * 3 * 3 - 3 + 9 + 6);
    let numbers = |hole: &ScrewHole| (hole.diameter, hole.depth, hole.style, hole.thread.clone());
    for (at, hole) in all.iter().enumerate() {
        assert!(all[..at].iter().all(|other| numbers(other) != numbers(hole)), "{hole:?}");
    }
}

/// The window's form of a hole and its list of standard parts take them from this file.
#[test]
fn t_fasten_01_the_table_is_exported_to_the_window() {
    let lines = |of: Vec<serde_json::Value>| of.iter().map(|one| format!("    {one}")).collect::<Vec<_>>().join(",\n");
    let made = |kind: StandardKind| {
        let sizes = SIZES.iter().filter(move |size| kind.is_made_in(size));
        sizes.map(|size| json!({ "size": size.name, "lengths": kind.usual_lengths(size) })).collect::<Vec<_>>()
    };
    let parts = StandardKind::ALL
        .map(|kind| json!({ "kind": kind, "title": kind.title(), "norm": kind.norm(), "sizes": made(kind) }));
    let holes = holes().map(|hole| json!(hole)).collect();
    let content =
        format!("{{\n  \"holes\": [\n{}\n  ],\n  \"parts\": [\n{}\n  ]\n}}\n", lines(holes), lines(parts.into()));
    serde_json::from_str::<serde_json::Value>(&content).unwrap();

    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/desktop/src/generated");
    let file = folder.join("screws.json");
    if fs::read_to_string(&file).ok().as_ref() != Some(&content) {
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(&file, content))
            .expect("the generated files can be written");
    }
}

/// Counted by hand from ISO 4762, as a check that columns were not mixed up.
#[test]
fn t_fasten_01_an_m3_cap_screw_is_the_one_of_the_norm() {
    let SocketHead { diameter, height, socket, socket_depth } = m("M3").cap;
    assert_eq!([diameter, height, socket, socket_depth], [5.68, 3.0, 2.5, 1.3]);
}
