//! Where a name could stand beside its component, and what speaks against each place.

use allsmith_copper_geometry::distance;
use allsmith_electronics_model::{Angle, Bounds, Frame, Point};

use super::{
    name::{Name, Spot},
    surroundings::{Surroundings, on_board_from, room},
};

/// Between a component and its name.
const BESIDE: i64 = 200_000;
/// How much further away it may stand if there is no room beside the component.
const FURTHER: [i64; 4] = [0, 300_000, 700_000, 1_200_000];
/// From one place to the next along a side of the component.
const STEP: i64 = 250_000;
/// Of them on either side of the middle.
const MOST_STEPS: i64 = 6;
/// Distances from a name to two components have to differ by that much, or nobody sees which one it belongs to.
const TELLING: i64 = 400_000;

/// What speaks against a place, compared with the middle above the component.
const BELOW: f64 = 0.1;
const ON_THE_RIGHT: f64 = 0.15;
const ON_THE_LEFT: f64 = 0.2;
const READ_UPWARDS: f64 = 0.4;
const AT_THE_END: f64 = 0.5;
const PER_MM_AWAY: f64 = 1.5;
const OVER_A_VIA: f64 = 0.5;
/// For one that stands as near to another component as to its own.
const DOUBTFUL: f64 = 0.6;

/// A place where nothing is in the way but perhaps another name.
pub struct Candidate {
    pub spot: Spot,
    pub cost: f64,
    /// Whether the name stands there now.
    pub is_here: bool,
}

/// All free places for a name, the best one first. The one where it stands is the best, unless the name is taken for that
/// of another component there.
pub fn of(name: &Name, surroundings: &Surroundings) -> Vec<Candidate> {
    let own = room(name.of, name.side).unwrap_or(Bounds { min: Point::ORIGIN, max: Point::ORIGIN });
    let on_board = on_board_from(name.of, own);
    // How much nearer it is to its own component than to the next one: -1 or less for the name of the other one, 1 or
    // more if there is no doubt.
    let lead = |spot: &Spot| {
        let away = distance(&on_board, &spot.surface);
        (surroundings.next_component(name, spot, away as i64 + TELLING) - away) / TELLING as f64
    };
    let here = Some(name.here()).filter(|spot| surroundings.is_free(name, spot)).map(|spot| {
        let cost = if lead(&spot) > -1.0 { 0.0 } else { DOUBTFUL };
        Candidate { spot, cost, is_here: true }
    });
    let beside = around(name, own).map(|(middle, angle, cost)| (name.around(middle, angle), cost));
    let beside = beside.filter(|(spot, _)| surroundings.is_free(name, spot)).map(|(spot, cost)| {
        let doubt = 1.0 - lead(&spot).clamp(0.0, 1.0);
        let cost = cost + DOUBTFUL * doubt + OVER_A_VIA * surroundings.vias_below(&spot) as f64;
        Candidate { spot, cost, is_here: false }
    });
    let mut found: Vec<_> = here.into_iter().chain(beside).collect();
    found.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    found
}

/// Along the four sides of the component, with the name along that side or across it: the middle of the name, the angle
/// at which it is read, and what speaks against it.
fn around(name: &Name, own: Bounds) -> impl Iterator<Item = (Point, Angle, f64)> {
    let frame = name.of.frame();
    let [long, high] = name.size();
    let ways = [(false, [long, high]), (true, [high, long])].into_iter().flat_map(move |(is_across, size)| {
        [[0, 1], [0, -1], [1, 0], [-1, 0]].map(|side| (reading(&frame, is_across), size, side))
    });
    ways.flat_map(move |(angle, size, [x, y])| {
        // First across this side of the component, then along it.
        let turned = |[width, height]: [i64; 2]| if x == 0 { [height, width] } else { [width, height] };
        let ([deep, wide], [depth, length]) = (turned([own.width(), own.height()]), turned(size));
        let [cos, sin] = angle.direction();
        let upwards = if sin.abs() > cos.abs() { READ_UPWARDS } else { 0.0 };
        let cost = upwards + cost_of_side(frame.vector([x as f64, y as f64]));
        FURTHER.into_iter().flat_map(move |further| {
            let out = (deep + depth) / 2 + BESIDE + further;
            along(wide, length).map(move |(way, share)| {
                let middle = own.center() + Point::nm(x * out + y.abs() * way, y * out + x.abs() * way);
                (frame.point(middle), angle, cost + AT_THE_END * share + PER_MM_AWAY * further as f64 / 1e6)
            })
        })
    })
}

fn cost_of_side([x, y]: [f64; 2]) -> f64 {
    match (y.abs() > x.abs(), x > 0.0, y > 0.0) {
        (true, _, true) => 0.0,
        (true, _, false) => BELOW,
        (false, true, _) => ON_THE_RIGHT,
        (false, false, _) => ON_THE_LEFT,
    }
}

/// How far from the middle of a side, each with its share of the way to the end. There, half of the shorter one still
/// lies beside the other.
fn along(side: i64, name: i64) -> impl Iterator<Item = (i64, f64)> {
    let most = side.max(name) / 2;
    let steps = (most / STEP).clamp(1, MOST_STEPS);
    (-steps..=steps).map(move |step| (most * step / steps, step.abs() as f64 / steps as f64))
}

/// The angle of a text along the component, or across it. Nobody has to read it upside down.
fn reading(footprint: &Frame, is_across: bool) -> Angle {
    let [x, y] = footprint.vector(if is_across { [0.0, 1.0] } else { [1.0, 0.0] });
    let angle = Angle::try_from(y.atan2(x).to_degrees()).unwrap_or_default();
    if angle.is_on_its_head() { angle + Angle::from_degrees(180) } else { angle }
}
