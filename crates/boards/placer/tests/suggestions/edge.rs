//! Connectors stand at the edge with their opening outwards.

use allsmith_copper_geometry::testing::mm;
use allsmith_electronics_model::{Bounds, Point, Side};

use crate::{
    bench::{Bench, applied, placed_component, problems, room, suggested},
    pieces::{header, mounting_hole, small, socket, two_rows},
};

const BOARD: Bounds = Bounds { min: Point::ORIGIN, max: Point::um(60_000, 40_000) };

/// How far something stands off the left, lower, right and upper edge, in micrometres.
fn to_edges(room: Bounds) -> [i64; 4] {
    let away = [room.min.x - BOARD.min.x, room.min.y - BOARD.min.y, BOARD.max.x - room.max.x, BOARD.max.y - room.max.y];
    away.map(|away| away / 1000)
}

#[test]
fn t_place_01_sockets_face_outwards_and_hang_over_the_edge() {
    for side in [Side::Front, Side::Back] {
        let mut bench = Bench::new(60.0, 40.0);
        let nets = ["A", "B", "C", "D"];
        bench.placed("U1", &two_rows(8, 1.27, 5.4), &nets, mm(30.0, 20.0), 0);
        let sockets = ["J1", "J2", "J3"].map(|name| bench.component(name, &socket(4), &nets));
        for (index, socket) in sockets.into_iter().enumerate() {
            bench.change(socket, |placed| {
                (placed.is_placed, placed.side, placed.at) = (true, side, mm(100.0, 30.0 * index as f64));
            });
        }
        let state = bench.state();
        let after = applied(&state, &suggested(&state, Some(&sockets)));
        assert_eq!(problems(&after), Vec::<String>::new());
        for socket in sockets {
            // Its room ends 2.5 mm beyond the end of its print, and the edge lies there or up to a step of the grid
            // further out.
            let over = to_edges(room(placed_component(&after, socket))).map(|away| -away);
            let furthest = *over.iter().max().unwrap();
            assert!((2_400..=2_525).contains(&furthest), "{over:?}");
            assert_eq!(over.iter().filter(|over| **over > 0).count(), 1, "{over:?}");
        }
    }
}

#[test]
fn t_place_01_long_headers_stand_along_the_edge_and_jumpers_anywhere() {
    let mut bench = Bench::new(60.0, 40.0);
    let nets = ["A", "B", "C", "D", "E", "F", "G", "H"];
    bench.placed("U1", &two_rows(8, 1.27, 5.4), &nets, mm(30.0, 20.0), 0);
    let long = bench.component("J1", &header(8), &["", "", "C", "D", "E", "F", "G", "H"]);
    let jumper = bench.component("J2", &header(2), &["A", "B"]);
    let state = bench.state();
    let after = applied(&state, &suggested(&state, None));
    assert_eq!(problems(&after), Vec::<String>::new());

    let place = room(placed_component(&after, long));
    let nearest = *to_edges(place).iter().min().unwrap();
    assert!(nearest <= 600, "{nearest}");
    let is_level = place.width() > place.height();
    let [left, low, right, high] = to_edges(place);
    assert_eq!(is_level, low.min(high) < left.min(right));
    let chip = placed_component(&after, jumper).at.distance(mm(30.0, 20.0));
    assert!(chip < 9e6, "{chip}");
}

#[test]
fn t_place_01_mounting_holes_take_the_corners() {
    let mut bench = Bench::new(60.0, 40.0);
    let holes = ["H1", "H2", "H3", "H4"].map(|name| bench.component(name, &mounting_hole(), &[]));
    for index in 0..30 {
        bench.component(&format!("R{index}"), &small(), &[&format!("N{index}"), &format!("N{}", index + 1)]);
    }
    let state = bench.state();
    let after = applied(&state, &suggested(&state, None));
    assert_eq!(problems(&after), Vec::<String>::new());
    // At which edges each of them stands.
    let mut corners = holes.map(|hole| to_edges(room(placed_component(&after, hole))).map(|away| away < 200));
    corners.sort_unstable();
    assert!(corners.iter().all(|edges| edges.iter().filter(|is_near| **is_near).count() == 2), "{corners:?}");
    assert!(corners.windows(2).all(|pair| pair[0] != pair[1]), "two in one corner: {corners:?}");
}
