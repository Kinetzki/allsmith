//! The list of every tool, in the order agents see them.

use crate::{
    catalog::{
        app, assemblies, boards, cables, circuits, drawings, electronic_parts, exchange, history, items, library, log,
        looks, make_part, measure, model, numbers, parts, problems, project, projects, render, routing, saving, script,
        shapes, simulation, simulation_models, sketch_tools, sketches, topology, window,
    },
    tool::Tool,
};

pub fn all() -> Vec<Tool> {
    [
        project::tools(),
        app::tools(),
        log::tools(),
        window::tools(),
        projects::tools(),
        saving::tools(),
        model::tools(),
        topology::tools(),
        measure::tools(),
        items::tools(),
        numbers::tools(),
        sketches::tools(),
        sketch_tools::tools(),
        parts::tools(),
        make_part::tools(),
        looks::tools(),
        assemblies::tools(),
        drawings::tools(),
        library::tools(),
        electronic_parts::tools(),
        shapes::tools(),
        circuits::tools(),
        cables::tools(),
        boards::tools(),
        problems::tools(),
        routing::tools(),
        simulation::tools(),
        simulation_models::tools(),
        history::tools(),
        render::tools(),
        exchange::tools(),
        script::tools(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
