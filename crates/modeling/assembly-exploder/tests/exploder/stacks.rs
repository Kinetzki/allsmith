//! Parts that lie on each other.

use crate::{
    assembly::{X, Z, assert_ways, up, ways},
    solids::{Part, base, block, cylinder, ring, walls},
};

#[test]
fn t_explode_01_parts_leave_on_the_side_on_which_they_lie() {
    let lid = block([100.0, 60.0], [10.0, 15.0]);
    let second_lid = block([80.0, 40.0], [15.0, 18.0]);
    let foot = block([20.0, 20.0], [-5.0, 0.0]);
    let stack = [base(), lid.clone(), second_lid.clone(), foot.clone()];
    let expected = [up(0.0), up(5.0), up(10.0), up(-5.0)];
    assert_ways("joined", &ways(&stack, &[(0, 1, Z), (1, 2, Z), (0, 3, Z)]), &expected);
    assert_ways("without joints", &ways(&stack, &[]), &expected);
    assert_ways("one lid only", &ways(&stack[..2], &[(0, 1, Z)]), &expected[..2]);
    let turned_round = [foot, second_lid, lid, base()];
    let joints = [(3, 2, Z), (2, 1, Z), (3, 0, Z)];
    assert_ways("in another order", &ways(&turned_round, &joints), &[up(-5.0), up(10.0), up(5.0), up(0.0)]);

    let ground = block([500.0, 400.0], [0.0, 10.0]).grounded();
    let foils = [10.0, 10.1].map(|from| block([400.0, 300.0], [from, from + 0.1]));
    let [lower, upper] = foils;
    let found = ways(&[ground.clone(), lower, upper], &[(0, 1, Z), (1, 2, Z)]);
    assert_ways("two foils of 0.1 mm", &found, &[0.0, 25.0, 50.0].map(up));
    let [left, right] = [-200.0, 200.0].map(|x| block([0.8, 400.0], [10.0, 310.0]).at([x, 0.0, 0.0]));
    let roof = block([500.0, 400.0], [310.0, 320.0]);
    let found = ways(&[ground, left, right, roof], &[(0, 1, Z), (0, 2, Z), (0, 3, Z)]);
    assert_ways("upright sheets of 0.8 mm", &found, &[0.0, 25.0, 25.0, 50.0].map(up));
}

#[test]
fn t_explode_08_equal_parts_at_the_same_height_leave_as_one() {
    let around_one = walls([20.0, 40.0], [14.0, 34.0], [4.0, 30.0]).at([-35.0, 0.0, 0.0]);
    let ground = block([100.0, 60.0], [0.0, 4.0]).and(&around_one).grounded();
    let block = block([10.0, 10.0], [4.0, 12.0]);
    let [between_walls, second, third, fourth] = [-35.0, -10.0, 4.0, 35.0].map(|x| block.at([x, 0.0, 0.0]));
    let joints = [1, 2, 3, 4].map(|child| (0, child, Z));
    let check = |case: &str, last: [&Part; 3], expected: [f64; 5]| {
        let [second, third, fourth] = last.map(Clone::clone);
        let parts = [ground.clone(), between_walls.clone(), second, third, fourth];
        assert_ways(case, &ways(&parts, &joints), &expected.map(up));
    };
    check("all equal", [&second, &third, &fourth], [0.0, 31.0, 31.0, 31.0, 31.0]);
    let turned = [&ground, &between_walls, &second, &third, &fourth].map(|part| part.turned(45.0));
    let extent = (100.0 + 60.0) * 0.5_f64.sqrt();
    let height = 26.0 + extent / 20.0;
    assert_ways("turned by 45°", &ways(&turned, &joints), &[0.0, height, height, height, height].map(up));
    check("one 1 mm higher", [&second, &third, &fourth.at(up(1.0))], [0.0, 31.0, 31.0, 31.0, 4.0]);
    let others = [&second, &third, &fourth].map(Part::like);
    check("other parts", others.each_ref(), [0.0, 31.0, 5.0, 5.0, 5.0]);

    let cube = block.at(up(-4.0));
    let in_one_place = [cube.clone().grounded(), cube.clone(), cube];
    assert_ways("in the same place", &ways(&in_one_place, &[]), &[0.0, 8.5, 17.0].map(up));
}

#[test]
fn t_explode_10_a_part_stays_near_to_the_one_it_is_joined_to() {
    let spacer = block([40.0, 40.0], [10.0, 20.0]);
    let plate = block([100.0, 60.0], [20.0, 24.0]);
    let nut = block([10.0, 10.0], [15.0, 20.0]).at([40.0, 20.0, 0.0]);
    let parts = [base(), spacer, plate, nut];
    let joined_to_plate = ways(&parts, &[(0, 1, Z), (1, 2, Z), (2, 3, Z)]);
    assert_ways("to the plate", &joined_to_plate, &[0.0, 5.0, 10.0, 5.0].map(up));
    let joined_to_base = ways(&parts, &[(0, 1, Z), (1, 2, Z), (0, 3, Z)]);
    assert_ways("to the base", &joined_to_base, &[0.0, 5.0, 10.0, 0.0].map(up));

    let spacer = |from: f64| block([40.0, 40.0], [from, from + 10.0]);
    let under_it = |heights: [f64; 2]| block([10.0, 10.0], heights).at([40.0, 20.0, 0.0]);
    let plate = block([100.0, 60.0], [30.0, 34.0]);
    let parts = [base(), spacer(10.0), spacer(20.0), plate, under_it([28.0, 30.0]), under_it([22.0, 28.0])];
    let cases = [
        ("washer and nut to the plate", &[(3, 4, Z), (3, 5, Z)][..]),
        ("the nut to the washer", &[(3, 4, Z), (4, 5, Z)]),
        ("the washer to the nut", &[(3, 5, Z), (5, 4, Z)]),
        ("only the nut, and the washer makes way", &[(3, 5, Z)]),
    ];
    for (case, under_the_plate) in cases {
        let joints = [&[(0, 1, Z), (1, 2, Z), (2, 3, Z)][..], under_the_plate].concat();
        assert_ways(case, &ways(&parts, &joints), &[0.0, 5.0, 10.0, 15.0, 10.0, 5.0].map(up));
    }
}

#[test]
fn t_explode_11_parts_that_have_nothing_to_do_with_each_other_come_apart_by_themselves() {
    let lid = block([100.0, 60.0], [10.0, 14.0]);
    let aside = [300.0, 0.0, 0.0];
    let second_base = block([100.0, 60.0], [0.0, 10.0]);
    let two_stacks = [base(), lid.clone(), second_base.at(aside), lid.like().at(aside)];
    assert_ways("two stacks", &ways(&two_stacks, &[]), &[0.0, 20.0, 0.0, 20.0].map(up));

    let shaft = cylinder(5.0, [0.0, 100.0]).lying().grounded();
    let gear = ring(12.0, 5.05, [70.0, 80.0]).lying();
    let mark = block([4.0, 4.0], [12.0, 14.0]).at([75.0, 0.0, 0.0]);
    let along = ways(&[shaft, gear, mark], &[(0, 1, X), (1, 2, Z)]);
    assert_ways("a mark on a gear", &along, &[[0.0; 3], [35.0, 0.0, 0.0], [35.0, 0.0, 5.0]]);

    let loose = block([10.0, 10.0], [40.0, 50.0]).at([80.0, 0.0, 0.0]);
    let with_loose = ways(&[base(), lid, loose], &[(0, 1, Z)]);
    assert_ways("a loose part", &with_loose, &[0.0, 6.75, 0.0].map(up));

    let angle = block([60.0, 5.0], [10.0, 30.0]).and(&block([5.0, 45.0], [10.0, 30.0]).at([-27.5, 25.0, 0.0]));
    let in_its_corner = block([20.0, 20.0], [10.0, 30.0]).at([-14.5, 14.0, 0.0]);
    let found = ways(&[base(), angle, in_its_corner], &[(0, 1, Z), (0, 2, Z)]);
    assert_ways("a block in the corner of an angle", &found, &[0.0, 5.0, 5.0].map(up));
    let [spacer, plate] = [[10.0, 20.0], [20.0, 40.0]].map(|heights| block([40.0, 30.0], heights));
    let reaches_in = block([20.0, 30.0], [10.0, 50.0]).at([29.7, 0.0, 0.0]);
    let found = ways(&[base(), spacer, plate, reaches_in], &[(0, 1, Z), (1, 2, Z), (0, 3, Z)]);
    assert_ways("a neighbour that reaches 0.3 mm into it", &found, &[0.0, 5.0, 10.0, 5.0].map(up));
}

#[test]
fn t_explode_12_the_largest_grounded_part_stays_or_the_largest_of_all() {
    let small = block([20.0, 20.0], [0.0, 10.0]);
    let large = block([100.0, 60.0], [10.0, 20.0]);
    let top = block([100.0, 60.0], [20.0, 24.0]);
    let check = |case: &str, grounded: [bool; 3], expected: [f64; 3]| {
        let mut parts = [small.clone(), large.clone(), top.clone()];
        parts.iter_mut().zip(grounded).for_each(|(part, is_grounded)| part.is_grounded = is_grounded);
        assert_ways(case, &ways(&parts, &[]), &expected.map(up));
    };
    check("two of them", [true, true, false], [-5.0, 0.0, 5.0]);
    check("a small one", [true, false, false], [0.0, 5.0, 10.0]);
    check("all", [true; 3], [-5.0, 0.0, 5.0]);
    check("none", [false; 3], [-5.0, 0.0, 5.0]);
    let thin = block([100.0, 60.0], [0.0, 3.3]);
    let twins = [thin.clone(), thin.at(up(7.3))];
    assert_ways("of equal ones the lower, if only the last digits differ", &ways(&twins, &[]), &[0.0, 1.0].map(up));
    let [aside, lower, upper] = [(-200.0, 0.0, 10.0), (0.0, 11.0, 10.009), (0.0, 22.0, 10.015)]
        .map(|(x, from, high)| block([10.0, 10.0], [from, from + high]).at([x, 0.0, 0.0]));
    assert_ways("of nearly equal ones", &ways(&[aside, lower, upper], &[]), &[0.0, -9.5, 0.0].map(up));
}
