//! Proposes how a 3D shape stands on a footprint (R82), from the surface of the one and the pads and lines of the other.
//! Nothing here performs I/O.

mod contacts;
mod extent;
mod fit;
mod solid;
mod turns;

use allsmith_electronics_model::{Footprint, Length, ShapePlace};
use allsmith_mesh_data::Mesh;
use fit::{Fit, Ground, SAME, Standing};
use solid::Solid;
use turns::{Stance, quarter_turns};

/// How many places are proposed (A564).
const MOST: usize = 6;

/// The best place first. The shape stands another way in each of them, and of equally good ones the one with the fewest
/// turns comes first. There is always at least one.
pub fn places(footprint: &Footprint, shape: &Mesh) -> Vec<ShapePlace> {
    let mut left = rated(footprint, shape);
    let mut places = Vec::with_capacity(MOST);
    while places.len() < MOST
        && let Some(best) = left.iter().map(|(fit, _)| fit.score).reduce(f64::max)
        && let Some(next) = left.iter().position(|(fit, _)| fit.score >= best - SAME)
    {
        places.push(left.remove(next).1);
    }
    places
}

/// The best place for each way to stand.
fn rated(footprint: &Footprint, shape: &Mesh) -> Vec<(Fit, ShapePlace)> {
    let solid = Solid::of(shape);
    let ground = Ground::of(footprint);
    // Turning the footprint instead of the shape saves looking for its pins and feet again.
    let grounds: [Ground; 4] = [0, 3, 2, 1].map(|quarters| ground.turned(quarters));
    let mut sides_up: Vec<(Stance, Option<Standing>)> = Vec::new();
    let mut rated = Vec::new();
    for stance in Stance::all() {
        let known = sides_up.iter().position(|(first, _)| stance.quarters_from(first).is_some());
        let side = known.unwrap_or_else(|| {
            sides_up.push((stance, Standing::new(solid.turned(&stance), ground.has_holes())));
            sides_up.len() - 1
        });
        let (first, standing) = &mut sides_up[side];
        let quarters = stance.quarters_from(first).unwrap_or_default();
        let fit = standing.as_mut().map(|standing| grounds[quarters].best(standing)).unwrap_or_default();
        let [x, y] = quarter_turns(fit.way, quarters);
        let offset = [x, y, -fit.seat].map(whole);
        rated.push((fit, ShapePlace { rotation: stance.rotation, offset, ..ShapePlace::default() }));
    }
    rated
}

/// To a whole micrometre, so that nobody has to read more digits than that.
fn whole(length: f64) -> Length {
    Length::from_um((length * 1e3).round() as i64)
}
