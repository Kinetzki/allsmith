//! The list of every tool, in the order agents see them.

use crate::{
    catalog::{
        assemblies, drawings, exchange, history, items, model, parts, project, render, script, sketches, topology,
    },
    tool::Tool,
};

pub fn all() -> Vec<Tool> {
    [
        project::tools(),
        model::tools(),
        topology::tools(),
        items::tools(),
        sketches::tools(),
        parts::tools(),
        assemblies::tools(),
        drawings::tools(),
        history::tools(),
        render::tools(),
        exchange::tools(),
        script::tools(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
