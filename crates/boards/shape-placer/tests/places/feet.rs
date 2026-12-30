//! T-SEAT-04: parts that lie on the board, or on the back of it.

use allsmith_electronics_model::{Board, Footprint, Length, Pad, Point, Shape, ShapePlace, Side};
use allsmith_mesh_data::Mesh;
use allsmith_shape_placer::places;

use crate::support::{Block, assert_it_finds_back, bare, blocks, copper, drawn, part, plated, round, stood, together};

const FEET: [i64; 4] = [-1_950, -650, 650, 1_950];

/// A body of this size, 0.1 mm above the board, with feet of this size around it.
fn chip([width, height]: [f32; 2], feet: &[([i64; 2], [f32; 2])]) -> Mesh {
    let foot = |([x, y], [long, wide]): &([i64; 2], [f32; 2])| -> Block {
        let [x, y] = [x, y].map(|place| *place as f32 / 1e3);
        [[x - long / 2.0, y - wide / 2.0, 0.0], [x + long / 2.0, y + wide / 2.0, 0.5]]
    };
    let body = [[-width / 2.0, -height / 2.0, 0.1], [width / 2.0, height / 2.0, 1.6]];
    blocks(&feet.iter().map(foot).chain([body]).collect::<Vec<_>>())
}

#[test]
fn t_seat_04_the_feet_of_a_chip_lie_on_their_pads() {
    let sides = || FEET.into_iter().flat_map(|y| [[-2_800, y], [2_800, y]]);
    let ends = || FEET.into_iter().flat_map(|x| [[x, -3_300], [x, 3_300]]);
    let across: Vec<_> = sides().map(|at| (at, [1.2, 0.4])).collect();
    let around: Vec<_> = across.iter().copied().chain(ends().map(|at| (at, [0.4, 1.2]))).collect();
    let pads = |along: bool| {
        let pads = sides().map(|at| copper("1", at, [1_600, 600], Side::Front));
        pads.chain(ends().filter(|_| along).map(|at| copper("1", at, [600, 1_600], Side::Front))).collect()
    };
    for (feet, has_ends) in [(&across, false), (&around, true)] {
        assert_it_finds_back(&chip([4.0, 5.0], feet), &part(pads(has_ends), [4_000, 5_000]));
    }
}

#[test]
fn t_seat_04_a_part_on_two_pads_and_a_round_one_lie_on_the_board() {
    let pads = |apart: i64, size| [-apart, apart].map(|x| copper("1", [x, 0], size, Side::Front)).to_vec();
    let resistor = blocks(&[[[-0.8, -0.4, 0.0], [0.8, 0.4, 0.45]]]);
    assert_it_finds_back(&resistor, &part(pads(750, [800, 950]), [1_600, 800]));

    let outline = Shape::Circle { center: Point::ORIGIN, radius: Length::from_um(3_000) };
    let round_one =
        Footprint { drawings: vec![drawn(outline, Side::Front)], ..part(pads(2_200, [2_000, 1_000]), [0; 2]) };
    assert_it_finds_back(&round([0.0; 2], 3.0, [0.0, 7.0]), &round_one);
}

/// Two holes for the pins of a switch, and pads for the socket on the back of the board.
fn for_socket() -> Footprint {
    let hole = |at: [i64; 2]| Pad { shape: plated("", at).shape, ..bare(at) };
    let mut pads = vec![hole([-3_000, -2_000]), hole([3_000, 0])];
    pads.extend([[-6_500, -2_000], [6_500, 0]].map(|at| copper("1", at, [2_500; 2], Side::Back)));
    let body = Shape::Rectangle { from: Point::um(-5_000, -4_000), to: Point::um(5_000, 2_000) };
    Footprint { drawings: vec![drawn(body, Side::Back)], ..part(pads, [0; 2]) }
}

/// Below a board of 1.6 mm: a body with a foot on each side, and a barrel into each hole.
fn socket() -> Mesh {
    let body = [[-5.0, -4.0, -3.4], [5.0, 2.0, -1.6]];
    let feet = [[-7.2, -2.8, -1.8], [5.0, -0.8, -1.8]].map(|[x, y, z]| [[x, y, z], [x + 2.2, y + 1.6, z + 0.2]]);
    let barrels = [[-3.0, -2.0], [3.0, 0.0]].map(|at| round(at, 0.7, [-1.6, -0.3]));
    together(&[&[blocks(&[&[body][..], &feet].concat())], &barrels[..]].concat())
}

#[test]
fn t_seat_04_a_socket_for_the_back_lies_below_the_board() {
    assert_it_finds_back(&socket(), &for_socket());
    let on = |thickness| places(&for_socket(), &socket(), Length::from_um(thickness))[0];
    assert_eq!(on(1_600), ShapePlace::default());
    assert_eq!(on(800), ShapePlace { offset: [0, 0, 800].map(Length::from_um), ..ShapePlace::default() });
}

/// A plate of 0.8 mm with a square hole above each of these places, which are 4 mm apart.
fn module(holes: &[f32]) -> Mesh {
    let mut mesh = Mesh::default();
    for x in holes {
        let first = mesh.positions.len() as u32 / 3;
        for reach in [2.0, 0.5] {
            for z in [0.0, 0.8] {
                let around = [[-reach, -reach], [reach, -reach], [reach, reach], [-reach, reach]];
                mesh.positions.extend(around.iter().flat_map(|[right, up]| [x + right, *up, z]));
            }
        }
        // The corners of the plate below and above, and then those of the hole.
        let quads = (0..4).flat_map(|side| {
            let next = (side + 1) % 4;
            let below = [side, side + 8, next + 8, next];
            let above = [side + 4, next + 4, next + 12, side + 12];
            let wall = [side + 8, side + 12, next + 12, next + 8];
            let outside = [side, next, next + 4, side + 4];
            let is_end =
                side % 2 == 0 || (side == 1 && Some(x) == holes.last()) || (side == 3 && Some(x) == holes.first());
            [Some(below), Some(above), Some(wall), is_end.then_some(outside)]
        });
        let corners = quads.flatten().flat_map(|[a, b, c, d]| [a, b, c, a, c, d]);
        mesh.indices.extend(corners.map(|corner| first + corner));
    }
    mesh
}

/// It can be soldered on by its edge or on pins. Its holes lie exactly on those of the footprint and are no pins. Turned
/// by half a turn it looks the same.
#[test]
fn t_seat_04_a_module_with_holes_of_its_own_lies_on_the_board() {
    let places = [-6_000, -2_000, 2_000, 6_000];
    let shape = module(&places.map(|x| x as f32 / 1e3));
    let numbers = ["1", "2", "3", "4"];
    let holes = numbers.iter().zip(places).map(|(number, x)| plated(number, [x, 0]));
    let pads = numbers.iter().zip(places).map(|(number, x)| copper(number, [x, -2_000], [1_500, 2_000], Side::Front));
    let chip = blocks(&[[[-1.0, -1.5, 0.8], [1.0, 1.5, 2.0]]]);
    assert_it_finds_back(&together(&[shape, chip]), &part(holes.chain(pads).collect(), [16_000, 4_000]));
}

#[test]
fn t_seat_04_what_has_no_pins_does_not_reach_into_the_board() {
    let shape = blocks(&[[[0.0; 3], [9.0, 3.0, 2.0]], [[2.0, 1.0, -0.7], [3.0, 2.0, 0.0]]]);
    let footprint = part(vec![copper("1", [0, 0], [8_000, 3_000], Side::Front)], [9_000, 3_000]);
    for place in places(&footprint, &shape, Board::USUAL_THICKNESS) {
        let low = stood(&shape, &place).iter().map(|corner| corner[2]).fold(f64::INFINITY, f64::min);
        assert!(low.abs() < 1e-6, "{low} with {place:?}");
    }
}
