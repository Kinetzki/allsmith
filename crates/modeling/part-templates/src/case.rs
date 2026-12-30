//! A case around a board (D156): two parts that are drawn where the board lies, with z = 0 at its underside. So they
//! stand right in an assembly with it as they are, whatever numbers they get later.

mod board;
mod choices;
mod edge;
mod numbers;
mod openings;
mod plan;
mod screws;
mod walls;

use allsmith_doc_model::{Feature, NumberEdit};

pub use board::{BoardComponent, BoardShape, Bulk, MountingHole};
pub use choices::{CaseChoices, CaseSizes};
pub use plan::{CaseOpening, CasePlan};
pub use screws::NeededPart;

use crate::{
    TemplateError,
    drawing::Drawing,
    size::Size,
    steps::{JOIN, NEW, Steps},
};
use plan::{Layout, laid_out};
use screws::by_size;
use walls::{INSIDE, LIP, OUTSIDE, RIM, Walls};

/// Between things that must not touch.
const FREE: f64 = 0.2;

/// The steps of a case and its lid, which are not in a project yet.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseParts {
    pub case: Vec<Feature>,
    pub lid: Vec<Feature>,
    /// The steps follow them, so they have to be in the project first.
    pub numbers: Vec<NumberEdit>,
    pub plan: CasePlan,
}

/// What the case will be like, for somebody who still chooses.
pub fn plan_case(board: &BoardShape, choices: &CaseChoices) -> Result<CasePlan, TemplateError> {
    laid_out(board, choices, "case").map(|(_, plan)| plan)
}

/// The names of the numbers begin with `prefix`, as in `case_wall`.
pub fn case(board: &BoardShape, choices: &CaseChoices, prefix: &str) -> Result<CaseParts, TemplateError> {
    let (layout, plan) = laid_out(board, choices, prefix)?;
    let (case, lid) = (layout.case()?.0, layout.lid()?.0);
    let numbers = layout.numbers.used_in(case.iter().chain(&lid));
    Ok(CaseParts { case, lid, numbers, plan })
}

impl Layout<'_> {
    fn walls(&self) -> Walls<'_> {
        Walls { outline: &self.outline, numbers: &self.numbers }
    }

    fn case(&self) -> Result<Steps, TemplateError> {
        let (walls, size) = (self.walls(), |formula: &str| self.numbers.size(formula));
        let mut steps = Steps::default();
        let outside = walls.drawn(size("-$below - $floor"), &[OUTSIDE])?;
        steps.up("Outside", outside, size("$floor + $below + $board + $above"), NEW);
        if self.has_ledge {
            steps.cut_above("Inside", walls.drawn(Size::from(0.0), &[INSIDE])?);
            steps.cut_above("Inside the ledge", walls.above_floor(size("-$below"))?);
            self.rooms.iter().for_each(|room| room.in_case(&mut steps, &self.numbers));
        } else {
            steps.cut_above("Inside", walls.drawn(size("-$below"), &[INSIDE])?);
        }
        // Deeper than the lip is long, so that the lid lies on the wall.
        steps.cut_above("Room for the lip", walls.drawn(size("$board + $above - $lip - $play"), &[RIM])?);
        self.cuts.iter().for_each(|cut| cut.in_case(&mut steps));
        if !self.posts.is_empty() {
            let posts = self.posts.iter().map(|post| (post.at, post.diameter()));
            steps.up("Posts", Drawing::on_board(size("-$below")).circles(posts), size("$below"), JOIN);
        }
        for (name, posts) in by_size(&self.posts) {
            let places = Drawing::on_board(Size::from(0.0)).points(posts.iter().map(|post| post.at));
            let (hole, depth) = (posts[0].insert.hole, size(&posts[0].depth()));
            steps.drill(&format!("Holes for {name} inserts"), places, hole, Some(depth));
        }
        Ok(steps)
    }

    fn lid(&self) -> Result<Steps, TemplateError> {
        let (walls, size) = (self.walls(), |formula: &str| self.numbers.size(formula));
        let underside = || size("$board + $above");
        let mut steps = Steps::default();
        steps.up("Lid", walls.drawn(underside(), &[OUTSIDE])?, size("$floor"), NEW);
        steps.down("Lip", walls.drawn(underside(), &[LIP, INSIDE])?, size("$lip"), JOIN);
        self.cuts.iter().for_each(|cut| cut.in_lid(&mut steps));
        if !self.posts.is_empty() {
            let tubes = self.posts.iter().map(|post| (post.at, post.tube()));
            steps.down("Tubes", Drawing::on_board(underside()).circles(tubes), size("$above"), JOIN);
        }
        for (name, posts) in by_size(&self.posts) {
            let places = Drawing::on_board(size("$board + $above + $floor"));
            let places = places.points(posts.iter().map(|post| post.at));
            steps.drill(&format!("Holes for {name} screws"), places, posts[0].size.holes.medium, None);
        }
        Ok(steps)
    }
}

/// To hundredths, which is exact enough and good to read in a formula. Corners of 3D shapes are known to a few
/// millionths, which must not make it a hundredth more.
fn rounded_up(length: f64) -> f64 {
    (length * 100.0 - 1e-3).ceil() / 100.0
}
