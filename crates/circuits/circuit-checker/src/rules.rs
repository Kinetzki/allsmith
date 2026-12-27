mod conflicts;
mod connections;
mod drivers;
mod footprints;
mod grid;
mod grounds;
mod labels;
mod old_models;
mod same_net;
mod similar;
mod split_pins;
mod units;
mod wires;

use crate::{findings::Findings, survey::Survey};

pub fn check(survey: &Survey, findings: &mut Findings) {
    connections::check(survey, findings);
    drivers::check(survey, findings);
    conflicts::check(survey, findings);
    grounds::check(survey, findings);
    labels::check(survey, findings);
    similar::check(survey, findings);
    same_net::check(survey, findings);
    split_pins::check(survey, findings);
    wires::check(survey, findings);
    grid::check(survey, findings);
    units::check(survey, findings);
    footprints::check(survey, findings);
    old_models::check(survey, findings);
}
