//! Proposes how a 3D shape stands on a footprint (R82), from the surface of the one and the pads and lines of the other.
//! Nothing here performs I/O.

mod contacts;
mod extent;
mod fit;
mod solid;
mod turns;

use allsmith_electronics_model::{Angle, Axis, Footprint, Length, ShapePlace, Side};
use allsmith_mesh_data::Mesh;
use contacts::is_flat_on;
use fit::{Fit, Ground, SAME, Standing};
use solid::Solid;
use turns::{Stance, quarter_turns};

/// How many places are proposed (A564).
const MOST: usize = 6;

/// The best place first. The shape stands another way in each of them, and of equally good ones the one with the fewest
/// turns comes first. There is always at least one. The thickness is that of the board, for shapes that go below it.
pub fn places(footprint: &Footprint, shape: &Mesh, thickness: Length) -> Vec<ShapePlace> {
    let mut table = Table::new(footprint, shape, thickness);
    let mut left: Vec<(f64, ShapePlace)> = Stance::all().iter().map(|stance| table.best(stance)).collect();
    let mut places = Vec::with_capacity(MOST);
    while places.len() < MOST
        && let Some(best) = left.iter().map(|(score, _)| *score).reduce(f64::max)
        && let Some(next) = left.iter().position(|(score, _)| *score >= best - SAME)
    {
        places.push(left.remove(next).1);
    }
    places
}

/// The best place for a shape that is turned a quarter further about an axis of the footprint, against the clock.
pub fn place_turned(
    footprint: &Footprint,
    shape: &Mesh,
    thickness: Length,
    from: [Angle; 3],
    about: Axis,
) -> ShapePlace {
    Table::new(footprint, shape, thickness).best(&Stance::of(from).further(about)).1
}

/// A shape and the footprint that it is set down on.
struct Table {
    solid: Solid,
    /// The front of the board, and its back if the footprint has pads there.
    surfaces: Vec<Surface>,
    thickness: f64,
}

/// One side of the board, seen as if it were up.
struct Surface {
    side: Side,
    /// Turned by none, one, two and three quarters. That saves looking for the pins and feet of a shape again.
    grounds: [Ground; 4],
    sides_up: Vec<(Stance, Option<Standing>)>,
}

impl Table {
    fn new(footprint: &Footprint, shape: &Mesh, thickness: Length) -> Self {
        let has_back = footprint.pads.iter().any(|pad| is_flat_on(Side::Back, pad));
        let sides = [Side::Front, Side::Back].into_iter().filter(|side| *side == Side::Front || has_back);
        let surfaces = sides.map(|side| Surface::new(footprint, side)).collect();
        Self { solid: Solid::of(shape), surfaces, thickness: thickness.mm() }
    }

    /// The best place for this way to stand, and how good it is.
    fn best(&mut self, stance: &Stance) -> (f64, ShapePlace) {
        let mut best: Option<(Side, Fit)> = None;
        for surface in &mut self.surfaces {
            let fit = surface.best(&self.solid, stance);
            if best.is_none_or(|(_, best)| fit.score > best.score + SAME) {
                best = Some((surface.side, fit));
            }
        }
        let (side, Fit { score, seat, way: [x, y] }) = best.unwrap_or_default();
        let offset = match side {
            Side::Front => [x, y, -seat],
            Side::Back => [-x, y, seat - self.thickness],
        };
        (score, ShapePlace { rotation: stance.rotation, offset: offset.map(whole), ..ShapePlace::default() })
    }
}

impl Surface {
    fn new(footprint: &Footprint, side: Side) -> Self {
        let ground = Ground::of(footprint, side);
        Self { side, grounds: [0, 3, 2, 1].map(|quarters| ground.turned(quarters)), sides_up: Vec::new() }
    }

    fn best(&mut self, solid: &Solid, stance: &Stance) -> Fit {
        let stance = if self.side == Side::Back { stance.turned_over() } else { *stance };
        let known = self.sides_up.iter().position(|(first, _)| stance.quarters_from(first).is_some());
        let up = known.unwrap_or_else(|| {
            self.sides_up.push((stance, Standing::new(solid.turned(&stance), self.grounds[0].has_holes())));
            self.sides_up.len() - 1
        });
        let (first, standing) = &mut self.sides_up[up];
        let quarters = stance.quarters_from(first).unwrap_or_default();
        let fit = standing.as_mut().map(|standing| self.grounds[quarters].best(standing)).unwrap_or_default();
        Fit { way: quarter_turns(fit.way, quarters), ..fit }
    }
}

/// To a whole micrometre, so that nobody has to read more digits than that.
fn whole(length: f64) -> Length {
    Length::from_um((length * 1e3).round() as i64)
}
