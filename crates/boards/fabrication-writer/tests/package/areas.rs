//! Filled areas in the files of the copper layers.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_electronics_model::*;
use allsmith_electronics_state::FilledArea;
use allsmith_fabrication_writer::package;

use crate::{
    bench::{Bench, mm},
    picture::Place,
    shapes::assert_only_level_cuts,
};

fn filled(net: Option<&str>, layer: CopperLayer, pieces: Vec<Region>) -> Arc<FilledArea> {
    let (area, net) = (AreaId::new(), net.map(NetName::from));
    Arc::new(FilledArea { area, layer, net, pieces, islands: Vec::new(), mark: 0 })
}

/// Counterclockwise from the lower left corner.
fn square(left: f64, low: f64, side: f64) -> Vec<Point> {
    let (right, high) = (left + side, low + side);
    vec![mm(left, low), mm(right, low), mm(right, high), mm(left, high)]
}

fn hole(corners: &[Place]) -> Vec<Point> {
    corners.iter().rev().map(|[x, y]| mm(*x, *y)).collect()
}

fn square_hole(left: f64, low: f64, side: f64) -> Vec<Point> {
    square(left, low, side).into_iter().rev().collect()
}

/// The border of the only region on the front of a board with this piece of copper.
fn drawn(piece: Region) -> (Bench, Vec<Place>) {
    let mut bench = Bench::new(2);
    bench.areas = vec![filled(Some("GND"), CopperLayer::FRONT, vec![piece])];
    let copper = bench.package().layer("F_Cu");
    let [object] = copper.objects.as_slice() else { panic!("one region holds everything") };
    let border = object.border().to_vec();
    (bench, border)
}

/// Twice the surface inside of the border in square nanometres. Cuts cancel themselves out.
fn doubled_surface(border: &[Place]) -> i128 {
    let corners: Vec<_> = border.iter().map(|place| place.map(|mm| (mm * 1e6).round() as i128)).collect();
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|([ax, ay], [bx, by])| ax * by - bx * ay).sum()
}

#[test]
fn t_fab_02_every_piece_of_an_area_is_a_region_with_its_net() {
    let with_hole = Region { outline: square(0.0, 0.0, 10.0), holes: vec![square_hole(4.0, 4.0, 2.0)] };
    let small = Region { outline: square(20.0, 0.0, 3.0), holes: Vec::new() };
    let mut bench = Bench::new(4);
    bench.areas = vec![
        filled(Some("GND"), CopperLayer::FRONT, vec![with_hole, small.clone()]),
        filled(Some("GND"), CopperLayer::inner(2).unwrap(), vec![small.clone()]),
        filled(None, CopperLayer::BACK, vec![small]),
        filled(Some("VCC"), CopperLayer::BACK, Vec::new()),
    ];
    let package = bench.package();
    let cases = [
        ("F_Cu", vec!["Conductor: region with 11 corners; net GND", "Conductor: region with 4 corners; net GND"]),
        ("In1_Cu", vec![]),
        ("In2_Cu", vec!["Conductor: region with 4 corners; net GND"]),
        ("B_Cu", vec!["NonConductor: region with 4 corners; no net"]),
        ("F_Mask", vec![]),
        ("B_Mask", vec![]),
    ];
    for (layer, expected) in cases {
        assert_eq!(package.layer(layer).described(), expected, "{layer}");
    }
    let front = package.layer("F_Cu");
    front.check(&[(3.0, 5.1, true), (5.0, 5.0, false), (7.0, 5.0, true), (21.0, 1.0, true), (15.0, 1.0, false)]);
    assert_only_level_cuts(front.objects[0].border());
}

/// They were taken away because nothing connects them.
#[test]
fn t_fab_02_islands_of_an_area_are_not_drawn() {
    let islands = vec![Region { outline: square(0.0, 0.0, 10.0), holes: Vec::new() }];
    let mut bench = Bench::new(2);
    bench.areas =
        vec![Arc::new(FilledArea { islands, ..FilledArea::clone(&filled(None, CopperLayer::FRONT, vec![])) })];
    assert_eq!(bench.package().layer("F_Cu").described(), [""; 0]);
}

/// Both start on the lower side of the area, so the way along that side has to visit them in their order.
#[test]
fn t_fab_02_two_holes_of_an_area_can_touch_the_same_level_side() {
    let triangle = |left: f64| hole(&[[left, 0.0], [left + 3.0, 2.0], [left + 1.0, 3.0]]);
    let holes = vec![triangle(12.0), triangle(5.0)];
    let (_, border) = drawn(Region { outline: square(0.0, 0.0, 20.0), holes });
    assert_eq!(border.len(), 12);
    assert_only_level_cuts(&border);
}

/// Squares and diamonds in the cells of a grid. Many touch each other or the border with a corner, or begin at the same
/// distance from the left.
#[test]
#[ignore = "slow"]
fn t_fab_02_holes_of_an_area_can_lie_anyhow() {
    const CELLS: usize = 7;
    let mut seed = 1u64;
    let mut random = |below: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    for round in 0..200 {
        let mut full = [[false; CELLS]; CELLS];
        let (mut holes, mut cases) = (Vec::new(), Vec::new());
        let mut surface = (CELLS * CELLS) as f64;
        for (column, row) in (0..CELLS).flat_map(|column| (0..CELLS).map(move |row| (column, row))) {
            let (left, low) = (column as f64, row as f64);
            let is_inside = |place: usize| (1..CELLS - 1).contains(&place);
            let has_room = is_inside(column) && is_inside(row) && !full[column - 1][row] && !full[column][row - 1];
            let taken = match random(4) {
                0 => 0.0,
                1 if has_room => {
                    full[column][row] = true;
                    holes.push(square_hole(left, low, 1.0));
                    1.0
                }
                2 => {
                    holes.push(square_hole(left + 0.25, low + 0.25, 0.5));
                    0.25
                }
                _ => {
                    let corners = [[0.0, 0.5], [0.5, 0.0], [1.0, 0.5], [0.5, 1.0]];
                    holes.push(hole(&corners.map(|[x, y]| [left + x, low + y])));
                    0.5
                }
            };
            surface -= taken;
            cases.push((left + 0.51, low + 0.52, taken == 0.0));
            cases.push((left + 0.03, low + 0.04, taken < 1.0));
        }
        let count = holes.len() as u64;
        holes.rotate_left(random(count.max(1)) as usize);
        let (bench, border) = drawn(Region { outline: square(0.0, 0.0, CELLS as f64), holes });
        assert_eq!(doubled_surface(&border), (surface * 2e12) as i128, "round {round}");
        assert_only_level_cuts(&border);
        bench.package().layer("F_Cu").check(&cases);
    }
}

/// Such as one for each via of a large board.
#[test]
fn t_fab_02_very_many_holes_in_an_area_do_no_harm() {
    const PLACES: [u32; 2] = [200, 100];
    let [columns, rows] = PLACES.map(|count| (0..count).map(|place| 0.05 + 0.1 * f64::from(place)));
    let holes = columns.flat_map(|x| rows.clone().map(move |y| square_hole(x, y, 0.05))).collect();
    let outline = vec![mm(0.0, 0.0), mm(20.1, 0.0), mm(20.1, 10.1), mm(0.0, 10.1)];
    let mut bench = Bench::new(2);
    bench.areas = vec![filled(None, CopperLayer::FRONT, vec![Region { outline, holes }])];
    let start = Instant::now();
    package(&bench.state(), None).unwrap();
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
}
