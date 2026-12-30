//! What can be chosen about a case, and what it is when nobody chooses (A772, A773).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{BoardShape, FREE, rounded_up, screws::Post};
use crate::{TemplateError, refused};

/// In millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CaseSizes {
    pub gap: f64,
    pub wall: f64,
    pub floor: f64,
    pub below: f64,
    pub above: f64,
    pub lip: f64,
    pub play: f64,
    pub opening: f64,
    pub corner: f64,
}

/// What somebody wants of a case. Whatever is left out is chosen to suit the board. Lengths are in millimetres.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, optional_fields)]
pub struct CaseChoices {
    /// Between the board and the walls.
    pub gap: Option<f64>,
    /// Thickness of the walls.
    pub wall: Option<f64>,
    /// Thickness of the floor and of the lid.
    pub floor: Option<f64>,
    /// Between the floor and the board.
    pub below: Option<f64>,
    /// Between the board and the lid.
    pub above: Option<f64>,
    /// How far the lid reaches into the walls.
    pub lip: Option<f64>,
    /// Between the lip of the lid and the walls.
    pub play: Option<f64>,
    /// Around what looks out of an opening.
    pub opening: Option<f64>,
    /// Radius of the upright edges.
    pub corner: Option<f64>,
    /// The walls follow the outline of the board. Otherwise the case is a box around it.
    pub follows_outline: Option<bool>,
    /// Screws go through the holes of the board, into inserts.
    pub screws: Option<bool>,
    /// References of the components that get an opening in the wall.
    pub openings: Option<Vec<String>>,
}

impl CaseSizes {
    pub(super) fn of(board: &BoardShape, choices: &CaseChoices) -> Self {
        let [highest, lowest] =
            [board.highest(), board.lowest()].map(|tallest| tallest.map_or(0.0, |(_, height)| height));
        let above = choices.above.unwrap_or(tenths(highest + 2.0));
        let play = choices.play.unwrap_or(0.3);
        let deepest = ((board.thickness + above - play) * 10.0 + 1e-6).floor() / 10.0;
        Self {
            gap: choices.gap.unwrap_or(1.0),
            wall: choices.wall.unwrap_or(2.0),
            floor: choices.floor.unwrap_or(2.0),
            below: choices.below.unwrap_or(tenths(lowest + 1.0).max(5.0)),
            above,
            lip: choices.lip.unwrap_or(deepest.min(3.0)),
            play,
            opening: choices.opening.unwrap_or(1.0),
            corner: choices.corner.unwrap_or(3.0),
        }
    }

    /// Leaves room for the inserts, and as much above the board that a usual screw fits, unless that is chosen.
    pub(super) fn suit(&mut self, posts: &[Post], board: f64, choices: &CaseChoices) {
        if choices.below.is_none() {
            let least = posts.iter().map(|post| tenths(post.least_below(self.floor)));
            self.below = least.fold(self.below, f64::max);
        }
        if choices.above.is_none() {
            let sizes = *self;
            let higher = (0..=60).map(|step| tenths(sizes.above + f64::from(step) / 10.0));
            let has_screws =
                |above: &f64| posts.iter().all(|post| post.screw(board, &Self { above: *above, ..sizes }).is_some());
            self.above = higher.into_iter().find(has_screws).unwrap_or(self.above);
        }
    }

    /// Whether each of them makes sense, and all of them together.
    pub(super) fn check(&self, board: f64) -> Result<(), TemplateError> {
        let Self { gap, wall, floor, below, above, lip, play, opening, corner } = *self;
        for (field, size, least, most) in [
            ("gap", gap, 0.2, 100.0),
            ("wall", wall, 1.0, 50.0),
            ("floor", floor, 0.5, 50.0),
            ("below", below, 1.0, 1000.0),
            ("above", above, 1.0, 1000.0),
            ("lip", lip, 0.5, 1000.0),
            ("play", play, 0.0, 2.0),
            ("opening", opening, 0.0, 50.0),
            ("corner", corner, 0.0, 100.0),
        ] {
            if !(least..=most).contains(&size) {
                return Err(refused(field, format!("has to be from {least} to {most} mm")));
            }
        }
        let most = 0.6 * wall - 0.3;
        if play > most + 1e-9 {
            let most = rounded_up(most);
            return Err(refused("play", format!("has to be at most {most} mm, or the lip would be too thin")));
        }
        let deepest = board + above - play;
        if lip > deepest + 1e-9 {
            let deepest = rounded_up(deepest);
            return Err(refused("lip", format!("has to be at most {deepest} mm, or it would reach below the board")));
        }
        Ok(())
    }

    /// Whether the board has room above and below, and the inserts have room in their posts.
    pub(super) fn check_room(&self, board: &BoardShape, posts: &[Post]) -> Result<(), TemplateError> {
        for (field, room, tallest) in [("above", self.above, board.highest()), ("below", self.below, board.lowest())] {
            if let Some((component, height)) = tallest
                && room < height + FREE - 1e-9
            {
                let (least, height, name) = (rounded_up(height + FREE), rounded_up(height), &component.name);
                let reason = format!("has to be at least {least} mm, because {name} takes {height} mm there");
                return Err(refused(field, reason));
            }
        }
        let narrow = posts.iter().find(|post| self.below < post.least_below(self.floor) - 1e-9);
        narrow.map_or(Ok(()), |post| {
            let (least, size) = (post.least_below(self.floor), post.size.name);
            Err(refused("below", format!("has to be at least {least} mm for the inserts of the {size} screws")))
        })
    }
}

fn tenths(length: f64) -> f64 {
    (length * 10.0 - 1e-4).ceil() / 10.0
}
