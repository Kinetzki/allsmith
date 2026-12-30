//! Checks on whole documents, used when loading them from files.

use super::{
    assembly, drawing, feature,
    links::{Links, Scope},
    values::{Check, Within, material, name, unique_ids},
};
use crate::{Assembly, Drawing, Part, Project};

pub(crate) fn part(part: &Part) -> Check {
    name("name", &part.name)?;
    part.material.as_ref().map_or(Ok(()), material).within("material")?;
    unique_ids("features", &part.features)?;
    part.features.iter().enumerate().try_for_each(|(at, item)| {
        feature::feature(Scope { features: &part.features, at, links: Links::MayBeBroken }, item)
            .within_item("features", at)
    })
}

pub(crate) fn assembly(project: &Project, assembly: &Assembly) -> Check {
    name("name", &assembly.name)?;
    assembly::assembly(project, assembly, Links::MayBeBroken)
}

pub(crate) fn drawing(project: &Project, drawing: &Drawing) -> Check {
    name("name", &drawing.name)?;
    drawing::drawing(project, drawing, Links::MayBeBroken)
}
