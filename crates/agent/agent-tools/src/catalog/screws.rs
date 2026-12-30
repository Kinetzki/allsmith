//! Holes by the size of a screw instead of by their numbers (A739).

use allsmith_doc_model::{FeatureKind, HoleStyle};
use allsmith_fasteners::{HoleTop, SIZES, ScrewFit, ScrewHead, ScrewHole, ScrewSize, hole};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{errors::invalid, tool::Outcome};

/// The metric screw that a hole is for.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Screw {
    /// M1.6, M2, M2.5, M3, M4, M5, M6, M8 or M10.
    size: String,
    #[serde(default)]
    fit: ScrewFit,
    #[serde(default)]
    head: ScrewHead,
}

impl Screw {
    /// Fills in what the table says about the hole, and returns that.
    pub fn fit_into(&self, step: &mut FeatureKind) -> Outcome<ScrewHole> {
        let FeatureKind::Hole { diameter, style, thread, .. } = step else {
            return Err(invalid("screw: only a hole is made for one"));
        };
        if *diameter != 0.0 || *style != HoleStyle::Simple || thread.is_some() {
            return Err(invalid("screw: it fills in `diameter`, `style` and `thread`, so leave them out"));
        }
        let Some(size) = ScrewSize::named(&self.size) else {
            let names = SIZES.map(|size| size.name).join(", ");
            return Err(invalid(format!("screw.size: has to be one of {names}")));
        };
        let Some(hole) = hole(size, self.fit, self.head) else {
            return Err(invalid(
                "screw: there is no such hole. Inserts are for M2 to M6, countersunk heads for M2 to M10, and a head \
                 needs a hole that the screw goes through",
            ));
        };
        *diameter = hole.diameter;
        *style = match hole.style {
            HoleTop::Simple => HoleStyle::Simple,
            HoleTop::Counterbore { diameter, depth } => HoleStyle::Counterbore { diameter, depth },
            HoleTop::Countersink { diameter, angle } => HoleStyle::Countersink { diameter, angle },
        };
        thread.clone_from(&hole.thread);
        Ok(hole)
    }
}
