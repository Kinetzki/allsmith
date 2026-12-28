//! Parts in holes and between walls.

use crate::{
    assembly::{X, Z, assert_ways, up, ways},
    solids::{Part, base, block, cylinder, drilled, ring, screw, tray, walls},
};

#[test]
fn t_explode_03_a_screw_leaves_on_the_side_of_its_head() {
    let from_above = screw(8.0).at(up(10.0));
    let from_below = screw(25.0).upside_down();
    let cases = [
        ("from above", 1.6, &from_above, 13.0),
        ("from below", 1.6, &from_below, -30.0),
        ("a thread that is larger than the hole", 1.25, &from_above, 13.0),
    ];
    for (case, radius, screw, height) in cases {
        let plate = drilled([100.0, 60.0], [0.0, 10.0], radius).grounded();
        assert_ways(case, &ways(&[plate, screw.clone()], &[(0, 1, Z)]), &[up(0.0), up(height)]);
    }

    let plate = drilled([100.0, 60.0], [0.0, 10.0], 1.6).grounded();
    let around_its_end = ring(5.0, 2.8, [-6.0, 0.0]);
    let found = ways(&[plate, screw(40.0).at(up(10.0)), around_its_end], &[(0, 1, Z), (0, 2, Z)]);
    assert_ways("a long one in a ring whose middle is higher", &found, &[0.0, 45.0, -5.0].map(up));
}

#[test]
fn t_explode_04_a_part_between_walls_leaves_over_them() {
    let board = block([80.0, 40.0], [10.0, 12.0]);
    let lid = block([100.0, 60.0], [30.0, 34.0]);
    let corners = [[-48.0, -28.0], [48.0, -28.0], [-48.0, 28.0], [48.0, 28.0]];
    let screws = corners.map(|[x, y]| screw(20.0).at([x, y, 34.0]));
    let case = [&[tray().grounded(), board.clone(), lid.clone()][..], &screws].concat();
    let joints = [(0, 1, Z), (0, 2, Z), (2, 3, Z), (2, 4, Z), (2, 5, Z), (2, 6, Z)];
    let heights = [0.0, 25.0, 25.0, 50.0, 50.0, 50.0, 50.0];
    assert_ways("a closed case", &ways(&case, &joints), &heights.map(up));
    let upside_down: Vec<Part> = case.iter().map(Part::upside_down).collect();
    assert_ways("upside down", &ways(&upside_down, &joints), &heights.map(|height| up(-height)));

    let floor = block([100.0, 60.0], [0.0, 4.0]);
    let wall = block([100.0, 4.0], [4.0, 30.0]);
    let (left, right) = (wall.at([0.0, 28.0, 0.0]), wall.at([0.0, -28.0, 0.0]));
    let mast = block([3.0, 40.0], [30.0, 100.0]).at([-48.5, 0.0, 0.0]);
    let [front, back] = [-28.0, 28.0].map(|y| block([3.0, 4.0], [4.0, 30.0]).at([0.0, y, 0.0]));
    let small = block([10.0, 10.0], [4.0, 12.0]);
    let wide = block([40.0, 30.0], [4.0, 12.0]);
    let cases = [
        ("in a wide tray", tray(), &small, 31.0),
        ("with a mast on one wall", tray().and(&mast), &small, 31.0),
        ("in an open channel", floor.and(&left).and(&right), &wide, 31.0),
        ("beside a single wall", floor.and(&left), &wide, 5.0),
        ("between two posts", floor.and(&front).and(&back), &wide, 5.0),
    ];
    for (case, around, block, height) in cases {
        assert_ways(case, &ways(&[around.grounded(), block.clone()], &[(0, 1, Z)]), &[up(0.0), up(height)]);
    }

    let channel = block([50.0, 40.0], [0.0, 4.0]).and(&walls([50.0, 40.0], [50.0, 32.0], [4.0, 30.0])).grounded();
    let rail = block([200.0, 20.0], [4.0, 14.0]).at([75.0, 0.0, 0.0]);
    assert_ways("longer than its channel", &ways(&[channel.clone(), rail], &[(0, 1, Z)]), &[0.0, 36.0].map(up));
    let cable = block([20.0, 20.0], [4.0, 6.0]).at([34.5, 0.0, 0.0]);
    assert_ways("only on the end of a channel", &ways(&[channel, cable], &[(0, 1, Z)]), &[0.0, 3.475].map(up));
    let sheet = walls([1000.0, 600.0], [999.0, 599.0], [0.5, 300.0]);
    let case = block([1000.0, 600.0], [0.0, 0.5]).and(&sheet).grounded();
    let found = ways(&[case, block([600.0, 300.0], [20.0, 22.0])], &[(0, 1, Z)]);
    assert_ways("between walls of 0.5 mm", &found, &[0.0, 330.0].map(up));

    for (case, from, height) in [("in a frame of its own", 10.0, 12.0), ("in a frame that begins higher", 11.0, 11.0)] {
        let frame = walls([100.0, 60.0], [92.0, 52.0], [from, 40.0]);
        let parts = [base(), board.clone(), frame, block([100.0, 60.0], [40.0, 44.0])];
        let found = ways(&parts, &[(0, 1, Z), (0, 2, Z), (2, 3, Z)]);
        assert_ways(case, &found, &[0.0, 5.0, height, height + 5.0].map(up));
    }

    let halves = [tray().grounded(), block([80.0, 40.0], [29.0, 31.0]), tray().upside_down().at(up(60.0))];
    let between = ways(&halves, &[(0, 1, Z), (0, 2, Z)]);
    assert_ways("between two halves", &between, &[0.0, 6.0, 12.0].map(up));
}

#[test]
fn t_explode_07_a_part_that_is_free_on_no_side_goes_to_where_its_middle_lies() {
    let shell = tray().and(&block([100.0, 60.0], [30.0, 34.0])).grounded();
    let core = block([80.0, 40.0], [5.0, 25.0]);
    assert_ways("a core in a shell", &ways(&[shell, core], &[(0, 1, Z)]), &[up(0.0), up(-30.0)]);

    let plate = drilled([100.0, 60.0], [0.0, 10.0], 2.05).grounded();
    for (case, heights, height) in [("pin above", [2.0, 14.0], 13.0), ("pin below", [-6.0, 8.0], -13.0)] {
        let pin = cylinder(2.0, heights);
        assert_ways(case, &ways(&[plate.clone(), pin], &[(0, 1, Z)]), &[up(0.0), up(height)]);
    }

    let beside_slot = |x: f64| block([46.0, 4.0], [28.0, 34.0]).at([x, 0.0, 0.0]);
    let below_and_above = block([100.0, 4.0], [10.0, 28.0]).and(&block([100.0, 4.0], [34.0, 60.0]));
    let panel = below_and_above.and(&beside_slot(-27.0)).and(&beside_slot(27.0));
    let pedestal = block([20.0, 20.0], [10.0, 29.0]).at([0.0, 18.0, 0.0]);
    let shelf = block([60.0, 24.0], [29.0, 33.0]).at([0.0, 14.5, 0.0]).and(&block([7.0, 5.0], [29.0, 33.0]));
    let found = ways(&[base(), panel, pedestal, shelf], &[(0, 1, Z), (0, 2, Z), (2, 3, Z)]);
    assert_ways("a panel with a tab in its slot", &found, &[0.0, 38.0, 5.0, 10.0].map(up));

    let finger = |heights: [f64; 2]| block([4.0, 4.0], heights).at([-48.0, -28.0, 0.0]);
    let front = block([96.0, 4.0], [10.0, 40.0]).at([2.0, -28.0, 0.0]);
    let front = front.and(&finger([10.0, 20.0])).and(&finger([30.0, 40.0]));
    let side = block([4.0, 56.0], [10.0, 40.0]).at([-48.0, 2.0, 0.0]).and(&finger([20.0, 30.0]));
    let found = ways(&[base(), front, side], &[(0, 1, Z), (0, 2, Z)]);
    assert_ways("two walls with finger joints", &found, &[0.0, 5.0, 40.0].map(up));

    let lid = block([100.0, 60.0], [30.0, 34.0]);
    let from_the_side = cylinder(1.5, [40.0, 50.0]).lying().at(up(20.0));
    let without_hole = ways(&[tray().grounded(), lid, from_the_side], &[(0, 1, Z), (0, 2, X)]);
    assert_ways("a screw in a wall without a hole", &without_hole, &[0.0, 16.5, 16.5].map(up));
}
