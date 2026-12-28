//! The direction in which most parts leave, and parts that leave in another one.

use allsmith_doc_model::{Point3, Transform};

use crate::{
    assembly::{Joint, X, Z, assert_ways, up, ways},
    solids::{Part, base, block, cylinder, drilled, ring, screw, tray},
};

/// Less than 1° from Z, and more.
const NEARLY_Z: Option<Point3> = Some([0.0, 0.008_727, 0.999_962]);
const TILTED: Option<Point3> = Some([0.0, 0.034_899, 0.999_391]);

/// Whether a plate on a base goes up, or one beside it goes away from it, when parts of these volumes are joined to the
/// base along these axes. The two plates have no joint.
#[track_caller]
fn assert_direction(case: &str, joined: &[(f64, Option<Point3>)], is_up: bool) {
    let plate = block([100.0, 60.0], [10.0, 12.0]);
    let beside = block([5.0, 60.0], [0.0, 10.0]).at([52.5, 0.0, 0.0]);
    let hanging = joined.iter().enumerate().map(|(at, (volume, _))| {
        block([10.0, 10.0], [-40.0, -40.0 + volume / 100.0]).at([20.0 * at as f64 - 40.0, 0.0, 0.0])
    });
    let parts: Vec<Part> = [base(), plate, beside].into_iter().chain(hanging).collect();
    let joints: Vec<Joint> = joined.iter().enumerate().map(|(at, (_, axis))| (0, at + 3, *axis)).collect();
    let expected = if is_up { [up(0.0), up(5.25), up(0.0)] } else { [up(0.0), up(0.0), [5.25, 0.0, 0.0]] };
    assert_ways(case, &ways(&parts, &joints)[..3], &expected);
}

#[test]
fn t_explode_02_parts_leave_along_the_axis_of_the_largest_joined_ones() {
    assert_direction("no joints", &[], true);
    assert_direction("a large part along Z, two small ones along X", &[(900.0, Z), (300.0, X), (300.0, X)], true);
    assert_direction("two that are larger together", &[(900.0, Z), (500.0, X), (500.0, X)], false);
    assert_direction("both ends of an axis", &[(900.0, Z), (500.0, X), (500.0, Some([-2.0, 0.0, 0.0]))], false);
    assert_direction("two axes 0.5° apart", &[(600.0, Z), (500.0, NEARLY_Z), (900.0, X)], true);
    assert_direction("two axes 2° apart", &[(600.0, Z), (500.0, TILTED), (900.0, X)], false);
    assert_direction("a joint without an axis", &[(900.0, None), (300.0, X)], false);
    assert_direction("an axis without a length", &[(900.0, Some([0.0; 3])), (300.0, X)], false);

    let (sin, cos) = 6.0_f64.to_radians().sin_cos();
    let (half_sin, half_cos) = 3.0_f64.to_radians().sin_cos();
    let place = Transform { translation: [1.0, 2.0, 3.0], rotation: [half_sin, 0.0, 0.0, half_cos] };
    let tilted = [base(), block([100.0, 60.0], [10.0, 14.0])].map(|part| Part { place, ..part });
    let expected = [up(0.0), [0.0, -5.0 * sin, 5.0 * cos]];
    assert_ways("all of it tilted by 6°", &ways(&tilted, &[(0, 1, Some([0.0, -sin, cos]))]), &expected);
}

#[test]
fn t_explode_05_a_part_leaves_on_its_free_side() {
    let floor = block([60.0, 40.0], [-20.0, -16.0]);
    let wall = |from: f64| drilled([40.0, 40.0], [from, from + 4.0], 1.6).lying();
    let body = floor.and(&wall(-30.0)).and(&wall(26.0)).grounded();
    let bolt = screw(10.0);
    let (left, right) = (bolt.upside_down().at(up(-30.0)).lying(), bolt.at(up(30.0)).lying());
    let lid = block([60.0, 40.0], [20.0, 24.0]);
    let found = ways(&[body, left, right, lid], &[(0, 1, X), (0, 2, X), (0, 3, Z)]);
    assert_ways("screws from both sides", &found, &[[0.0; 3], [-13.2, 0.0, 0.0], [13.2, 0.0, 0.0], up(3.2)]);

    let upright = drilled([40.0, 40.0], [40.0, 50.0], 1.6).lying().at(up(24.0));
    let body = block([100.0, 60.0], [0.0, 4.0]).and(&upright).grounded();
    let bolt = screw(30.0).at(up(50.0)).lying().at(up(24.0));
    let around_its_end = ring(5.0, 2.8, [34.0, 40.0]).lying().at(up(24.0));
    let parts = [body, bolt, around_its_end, block([100.0, 60.0], [44.0, 50.0])];
    let expected = [[0.0; 3], [35.1, 0.0, 0.0], [-5.1, 0.0, 0.0], up(5.1)];
    let found = ways(&parts, &[(0, 1, X), (0, 2, X), (0, 3, Z)]);
    assert_ways("a screw in a ring whose middle is farther out", &found, &expected);

    let half = block([50.0, 40.0], [0.0, 30.0]);
    let halves = [half.at([-25.0, 0.0, 0.0]).grounded(), half.like().at([25.0, 0.0, 0.0])];
    for (case, axis) in [("two halves along X", X), ("two halves along Z", Z)] {
        assert_ways(case, &ways(&halves, &[(0, 1, axis)]), &[[0.0; 3], [5.0, 0.0, 0.0]]);
    }
    let beside = [base(), block([20.0, 20.0], [0.0, 10.0]).at([60.5, 0.0, 0.0])];
    assert_ways("0.5 mm beside, along X", &ways(&beside, &[(0, 1, X)]), &[[0.0; 3], [5.5, 0.0, 0.0]]);
    assert_ways("0.5 mm beside, along Z", &ways(&beside, &[(0, 1, Z)]), &[[0.0; 3], [6.0, 0.0, 0.0]]);

    let lid = block([100.0, 60.0], [10.0, 14.0]);
    let beside = block([10.0, 10.0], [0.0, 10.0]).at([55.0, 0.0, 0.0]);
    let post = block([10.0, 10.0], [0.0, 30.0]).at([67.0, 0.0, 0.0]);
    let found = ways(&[base(), lid, beside, post], &[(0, 1, Z), (0, 2, X)]);
    assert_ways("over a post on its way", &found, &[[0.0; 3], up(6.1), [28.1, 0.0, 0.0], [0.0; 3]]);

    let small = block([10.0, 10.0], [10.0, 30.0]);
    let large = block([40.0, 30.0], [10.0, 30.0]).at([25.0, 0.0, 0.0]);
    let lid = block([100.0, 60.0], [30.0, 35.0]);
    let found = ways(&[base(), small, large, lid], &[(1, 2, X), (0, 3, Z)]);
    assert_ways("beside a smaller one, which stays", &found, &[up(0.0), up(5.0), [5.0, 0.0, 5.0], up(10.0)]);
}

#[test]
fn t_explode_06_a_ring_leaves_its_shaft_over_the_nearer_end() {
    let shaft = cylinder(5.0, [0.0, 100.0]).grounded();
    let [low, high] = [20.0, 70.0].map(|from| ring(12.0, 5.05, [from, from + 10.0]));
    let of_two = |parts: [&Part; 2]| ways(&parts.map(Clone::clone), &[(0, 1, Z)]);
    assert_ways("near the upper end", &of_two([&shaft, &high]), &[up(0.0), up(35.0)]);
    assert_ways("near the lower end", &of_two([&shaft, &low]), &[up(0.0), up(-35.0)]);
    let both = ways(&[shaft.clone(), low.clone(), high.clone()], &[(0, 1, Z), (0, 2, Z)]);
    assert_ways("both at once", &both, &[0.0, -35.0, 35.0].map(up));
    let lying = ways(&[shaft, low, high].map(|part| part.lying()), &[(0, 1, X), (0, 2, X)]);
    assert_ways("lying", &lying, &[[0.0; 3], [-35.0, 0.0, 0.0], [35.0, 0.0, 0.0]]);

    let lower_half = tray().at(up(-30.0)).grounded();
    let upper_half = tray().upside_down().at(up(30.0));
    let shaft = cylinder(5.0, [-44.0, 44.0]).lying();
    let [left, right] = [-30.0, 10.0].map(|from| ring(14.0, 5.05, [from, from + 8.0]).lying());
    let housing = [lower_half, shaft, left, right, upper_half];
    let found = ways(&housing, &[(0, 1, X), (1, 2, X), (1, 3, X), (0, 4, Z)]);
    let expected = [up(0.0), up(10.0), [-33.0, 0.0, 10.0], [45.0, 0.0, 10.0], up(20.0)];
    assert_ways("gears in a housing of two halves", &found, &expected);

    let marks = [-26.0, 14.0].map(|x| block([4.0, 4.0], [14.0, 16.0]).at([x, 0.0, 0.0]));
    let housing = [housing.as_slice(), &marks].concat();
    let found = ways(&housing, &[(0, 1, X), (1, 2, X), (1, 3, X), (0, 4, Z), (2, 5, Z), (3, 6, Z)]);
    assert_ways("a mark on each gear", &found[5..], &[[-33.0, 0.0, 15.0], [45.0, 0.0, 15.0]]);
}

#[test]
fn t_explode_17_what_is_joined_to_a_part_that_leaves_sideways_goes_along_and_comes_off_it() {
    let aside = [60.0, 0.0, 0.0];
    let lid = block([100.0, 60.0], [10.0, 14.0]);
    let beside = block([20.0, 20.0], [0.0, 13.0]).at(aside);
    let cap = block([20.0, 20.0], [13.0, 15.0]).at(aside);
    let foot = block([10.0, 10.0], [-4.0, 0.0]).at(aside);
    let parts = [base(), lid.clone(), beside, cap, foot];
    let expected = [up(0.0), up(6.0), [6.0, 0.0, 0.0], [6.0, 0.0, 6.0], [6.0, 0.0, -6.0]];
    assert_ways("cap and foot", &ways(&parts, &[(0, 1, Z), (0, 2, X), (2, 3, Z), (2, 4, Z)]), &expected);

    let bracket = drilled([20.0, 20.0], [6.0, 10.0], 1.6).at(aside);
    let bolt = screw(9.0).at(up(10.0)).at(aside);
    let nut = ring(3.0, 1.55, [2.0, 6.0]).at(aside);
    let parts = [base(), lid, bracket, bolt, nut];
    let expected = [up(0.0), up(6.0), [6.0, 0.0, 0.0], [6.0, 0.0, 15.0], [6.0, 0.0, -6.0]];
    for (case, holder) in [("a nut under the bracket", 2), ("a nut on the screw", 3)] {
        let joints = [(0, 1, Z), (0, 2, X), (2, 3, Z), (holder, 4, Z)];
        assert_ways(case, &ways(&parts, &joints), &expected);
    }
}

#[test]
fn t_explode_18_parts_that_leave_on_the_same_side_come_off_each_other() {
    let along = |way: f64| [way, 0.0, 0.0];
    let both_on_the_first = [(0, 1, Z), (0, 2, X), (0, 3, X)];
    let outer_on_inner = [(0, 1, Z), (0, 2, X), (2, 3, X)];
    let inner_on_outer = [(0, 1, Z), (0, 3, X), (3, 2, X)];

    let housing = block([100.0, 60.0], [0.0, 60.0]).grounded();
    let lid = block([110.0, 70.0], [60.0, 70.0]);
    let [gasket, pump] = [[50.0, 51.0], [51.0, 80.0]].map(|span| block([40.0, 40.0], span).lying().at(up(30.0)));
    let parts = [housing, lid, gasket, pump];
    let nearly_x = Some([0.999_962, 0.008_727, 0.0]);
    let two_axes = [(0, 1, Z), (0, 2, X), (0, 3, nearly_x)];
    for joints in [both_on_the_first, outer_on_inner, inner_on_outer, two_axes] {
        let case = format!("gasket and pump, {joints:?}");
        assert_ways(&case, &ways(&parts, &joints), &[up(0.0), up(6.75), along(6.75), along(13.5)]);
    }

    let wall = drilled([40.0, 40.0], [40.0, 50.0], 1.6).lying().at(up(20.0));
    let body = block([90.0, 60.0], [0.0, 40.0]).at([-5.0, 0.0, 0.0]).and(&wall).grounded();
    let lid = block([100.0, 60.0], [40.0, 50.0]);
    let cover = drilled([30.0, 30.0], [50.0, 53.0], 1.6).lying().at(up(20.0));
    let bolt = screw(11.0).at(up(53.0)).lying().at(up(20.0));
    let parts = [body, lid, cover, bolt];
    for joints in [both_on_the_first, outer_on_inner, inner_on_outer] {
        let case = format!("a cover and its screw, {joints:?}");
        assert_ways(&case, &ways(&parts, &joints), &[up(0.0), up(5.25), along(5.25), along(21.5)]);
    }

    let bearing = |from: f64| drilled([20.0, 20.0], [from, from + 10.0], 5.05).lying().at(up(20.0));
    let shaft = cylinder(5.0, [-45.0, 45.0]).lying().at(up(20.0));
    let parts = [base(), bearing(-40.0), bearing(30.0), shaft, block([100.0, 60.0], [30.0, 40.0])];
    let found = ways(&parts, &[(0, 1, Z), (0, 2, Z), (1, 3, X), (0, 4, Z)]);
    let expected = [up(0.0), up(5.0), up(5.0), [90.0, 0.0, 5.0], up(10.0)];
    assert_ways("a shaft in two blocks, joined to one of them", &found, &expected);
}
