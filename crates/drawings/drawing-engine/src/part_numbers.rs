//! Numbers in circles around a view. Each has a leader to a part that has this number in the bill of materials.

use std::collections::BTreeMap;

use allsmith_doc_model::{InstanceId, Point2};
use allsmith_sheet_model::{PART_NUMBER_RADIUS, PartNumber, PartNumbers};
use glam::{DVec2, dvec2};

use crate::{area::Area, projection::Spots, render::ListedPart, room::Room};

/// Between the middles of two circles.
const PITCH: f64 = 2.0 * PART_NUMBER_RADIUS + 2.0;
/// From the outline of the view to the nearest circles.
const NEAREST: f64 = 10.0;
/// Circles move this much further out where they do not fit or are in the way, up to the farthest.
const STEP: f64 = 5.0;
const FARTHEST: f64 = 100.0;
/// How much further out all of them may go for each leader that then no longer runs through something.
const WORTH: f64 = 20.0;
/// Differences below this many millimetres come from rounding.
const ROUNDING: f64 = 1e-6;

const TEXT_HEIGHT: f64 = 3.5;
/// Three digits only fit into the circle when they are smaller.
const SMALL_TEXT_HEIGHT: f64 = 2.5;

/// What a view knows about the parts that it shows.
pub struct Shown<'a> {
    pub parts: &'a [ListedPart],
    /// On the paper.
    pub spots: Spots,
    /// Numbers that somebody has put somewhere, seen from the centre of the view.
    pub places: &'a BTreeMap<InstanceId, Point2>,
    pub centre: DVec2,
    /// Around everything that the view draws of the model.
    pub outline: Area,
}

/// Something that gets a number, and where it can be seen.
struct Wanted<'a> {
    row: usize,
    spots: Vec<(InstanceId, &'a [DVec2])>,
}

/// A circle and what it points to.
#[derive(Clone)]
struct Circle {
    row: usize,
    at: DVec2,
    instance: InstanceId,
    spot: DVec2,
}

/// Leaves out the parts that cannot be seen, and those for which there is no room.
pub fn number_parts(shown: &Shown<'_>, room: &Room) -> PartNumbers {
    let mut circles = Vec::new();
    let mut wanted = Vec::new();
    for (row, part) in shown.parts.iter().enumerate() {
        let seen = |instance: &InstanceId| Some((*instance, shown.spots.get(instance)?.as_slice()));
        let spots: Vec<_> = part.instances.iter().filter_map(seen).filter(|(_, spots)| !spots.is_empty()).collect();
        let placed = spots.iter().filter_map(|(instance, spots)| {
            let at = shown.centre + DVec2::from_array(*shown.places.get(instance)?);
            Some(Circle { row, at, instance: *instance, spot: nearest(spots, at)? })
        });
        let first = circles.len();
        circles.extend(placed);
        if circles.len() == first && !spots.is_empty() {
            wanted.push(Wanted { row, spots });
        }
    }
    let placed: Vec<_> = circles.iter().map(Circle::leader).collect();
    circles.extend(around(shown.outline, &wanted, &room.with_numbers(&placed)));
    circles.sort_by_key(|circle| circle.row);

    let is_left_out = |row: &usize| circles.iter().all(|circle| circle.row != *row);
    let left_out = (0..shown.parts.len()).filter(is_left_out).map(|row| shown.parts[row].name.clone()).collect();
    PartNumbers {
        numbers: circles.iter().map(|circle| circle.on_paper(shown.parts)).collect(),
        left_out,
        problem: None,
    }
}

impl Circle {
    fn leader(&self) -> [DVec2; 2] {
        [self.at, self.spot]
    }

    fn on_paper(&self, parts: &[ListedPart]) -> PartNumber {
        let number = self.row as u32 + 1;
        let way = self.spot - self.at;
        let is_apart = way.length() > PART_NUMBER_RADIUS;
        let leader = is_apart.then(|| [self.at + way.normalize() * PART_NUMBER_RADIUS, self.spot]);
        PartNumber {
            number,
            instance: self.instance,
            name: parts[self.row].name.clone(),
            at: self.at.to_array(),
            text_height: if number > 99 { SMALL_TEXT_HEIGHT } else { TEXT_HEIGHT },
            leader: leader.map(|ends| ends.map(|end| end.to_array())),
        }
    }
}

/// Puts the circles into rows and columns around the outline, but not beyond the border of the sheet. They are near to
/// the outline, unless further out fewer leaders run through other circles and texts.
fn around(outline: Area, wanted: &[Wanted<'_>], room: &Room) -> Vec<Circle> {
    if wanted.is_empty() {
        return Vec::new();
    }
    let border = room.along_border();
    let mut best: Option<(f64, Vec<Circle>)> = None;
    let mut distance = NEAREST;
    while distance <= best.as_ref().map_or(FARTHEST, |(price, _)| price.min(FARTHEST)) {
        let mut places = ring(outline.widened(distance + PART_NUMBER_RADIUS).within(border));
        places.retain(|at| room.is_free(*at));
        if places.len() >= wanted.len() {
            let circles = join(wanted, &places, |_| 0.0);
            let in_the_way = room.in_the_way(&circles.iter().map(Circle::leader).collect::<Vec<_>>());
            let price = distance + WORTH * in_the_way as f64;
            if best.as_ref().is_none_or(|(least, _)| price < *least) {
                best = Some((price, circles));
            }
        }
        distance += STEP;
    }
    if let Some((_, circles)) = best {
        return circles;
    }
    // The sheet is too full. Then they stand along its border, where they can be dragged from.
    let places = ring(border);
    let fitting = &wanted[..wanted.len().min(places.len())];
    join(fitting, &places, |at| room.price(at))
}

/// Places for circles along the sides of a rectangle.
fn ring(sides: Area) -> Vec<DVec2> {
    let (centre, half) = (sides.centre(), (sides.high - sides.low) / 2.0);
    let along = |half: f64| {
        let most = (half / PITCH + ROUNDING).floor() as i32;
        (-most..=most).map(|step| f64::from(step) * PITCH)
    };
    let mut places: Vec<DVec2> = Vec::new();
    if half.min_element() < 0.0 {
        return places;
    }
    for level in [half.y, -half.y] {
        places.extend(along(half.x).map(|x| centre + dvec2(x, level)));
    }
    if half.y >= PITCH {
        for side in [-half.x, half.x] {
            places.extend(along(half.y - PITCH).map(|y| centre + dvec2(side, y)));
        }
    }
    places
}

/// Gives each its own place, with leaders that are as short as moving one of them or swapping two can make them. Two
/// leaders that cross would become shorter by a swap, so none do.
fn join(wanted: &[Wanted<'_>], places: &[DVec2], extra: impl Fn(DVec2) -> f64) -> Vec<Circle> {
    let extra: Vec<f64> = places.iter().map(|at| extra(*at)).collect();
    let length = |item: &Wanted<'_>, at: DVec2| {
        let spots = item.spots.iter().flat_map(|(_, spots)| *spots);
        spots.map(|spot| spot.distance_squared(at)).fold(f64::INFINITY, f64::min).sqrt()
    };
    let lengths: Vec<Vec<f64>> = wanted
        .iter()
        .map(|item| places.iter().zip(&extra).map(|(at, extra)| length(item, *at) + extra).collect())
        .collect();
    let circle = |(item, place): (&Wanted<'_>, usize)| {
        let at = places[place];
        let nearest = item.spots.iter().filter_map(|(instance, spots)| Some((*instance, nearest(spots, at)?)));
        let (instance, spot) = nearest.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))?;
        Some(Circle { row: item.row, at, instance, spot })
    };
    wanted.iter().zip(shortest(&lengths)).filter_map(circle).collect()
}

/// The column that each row gets, so that no move to a free one and no swap makes the sum of all lengths smaller. There
/// must be as many columns as rows.
fn shortest(lengths: &[Vec<f64>]) -> Vec<usize> {
    let columns = lengths.first().map_or(0, Vec::len);
    let mut pairs: Vec<(usize, usize)> =
        (0..lengths.len()).flat_map(|row| (0..columns).map(move |column| (row, column))).collect();
    pairs.sort_by(|a, b| lengths[a.0][a.1].total_cmp(&lengths[b.0][b.1]));
    let (mut chosen, mut is_free) = (vec![None; lengths.len()], vec![true; columns]);
    for (row, column) in pairs {
        if chosen[row].is_none() && is_free[column] {
            (chosen[row], is_free[column]) = (Some(column), false);
        }
    }
    let mut chosen: Vec<usize> = chosen.into_iter().flatten().collect();
    loop {
        let mut is_done = true;
        for row in 0..chosen.len() {
            for column in 0..columns {
                if is_free[column] && lengths[row][column] < lengths[row][chosen[row]] - ROUNDING {
                    (is_free[chosen[row]], is_free[column]) = (true, false);
                    (chosen[row], is_done) = (column, false);
                }
            }
            for other in 0..row {
                let (own, others) = (chosen[row], chosen[other]);
                let now = lengths[row][own] + lengths[other][others];
                if lengths[row][others] + lengths[other][own] < now - ROUNDING {
                    chosen.swap(row, other);
                    is_done = false;
                }
            }
        }
        if is_done {
            return chosen;
        }
    }
}

fn nearest(spots: &[DVec2], to: DVec2) -> Option<DVec2> {
    spots.iter().copied().min_by(|a, b| a.distance_squared(to).total_cmp(&b.distance_squared(to)))
}
