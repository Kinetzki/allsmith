//! The list of every tool, in the order agents see them.

use crate::{
    catalog::{
        assemblies, boards, circuits, drawings, electronic_parts, exchange, history, items, library, model, parts,
        problems, project, render, routing, script, simulation, sketches, topology,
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
        library::tools(),
        electronic_parts::tools(),
        circuits::tools(),
        boards::tools(),
        problems::tools(),
        routing::tools(),
        simulation::tools(),
        history::tools(),
        render::tools(),
        exchange::tools(),
        script::tools(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
