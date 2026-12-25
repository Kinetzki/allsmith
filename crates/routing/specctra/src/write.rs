use std::collections::BTreeSet;

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::NetName;
use allsmith_electronics_state::BoardState;
use thiserror::Error;

use crate::{
    Names,
    classes::Classes,
    contents::Contents,
    distances::Need,
    grid::{At, Um, spot, steps_up},
    ground::Ground,
    labels::Label,
    lists::Lists,
    nets::Nets,
    planes::write_planes,
};

#[derive(Debug, Clone)]
pub struct RouterInput {
    /// In Specctra's DSN format.
    pub file: Vec<u8>,
    pub names: Names,
    /// References of the components without a place. They are not in the file.
    pub left_out: Vec<String>,
    /// How many connections are open among the nets to route. Those to components without a place do not count.
    pub open: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WriteError {
    #[error("the board has no outline: {reason}")]
    NoOutline { reason: String },
}

/// `copper` is that of the same state, with its areas. `nets` are the ones to route. Without them, all that have open
/// connections are, and all that have a copper area, because a track can cut an area in two and the router then joins
/// it again.
///
/// The file has no words for three of the board's rules: the smallest width of a track, the distance between copper and
/// holes, and the one between holes. The router has to be told them when it is started.
pub fn write(state: &BoardState, copper: &Copper, nets: Option<&BTreeSet<NetName>>) -> Result<RouterInput, WriteError> {
    let ground = Ground::new(state, copper)?;
    let nets = Nets::new(&ground, nets);
    let mut contents = Contents::new(&ground, &nets);
    let classes = Classes::new(&ground, &nets.to_route, &mut contents.distances);
    let names = Names::new(&ground, &nets, &classes);
    let left_out = state.footprints.iter().filter(|footprint| !footprint.is_placed);
    Ok(RouterInput {
        file: file(&ground, &nets, contents, &classes).into_bytes(),
        names,
        left_out: left_out.map(|footprint| footprint.reference.clone()).collect(),
        open: nets.open,
    })
}

/// The number that `write` gives for the same board as `RouterInput::open`.
pub fn count_open(state: &BoardState, copper: &Copper, nets: Option<&BTreeSet<NetName>>) -> Result<usize, WriteError> {
    Ok(Nets::new(&Ground::new(state, copper)?, nets).open)
}

fn file(ground: &Ground, nets: &Nets, mut contents: Contents, classes: &Classes) -> String {
    let edge = contents.distances.class(Need::Edge);
    let mut file = Lists::default();
    file.around("pcb board", |file| {
        file.around("parser", |parser| {
            parser.add("string_quote \"");
            parser.add("space_in_quoted_tokens on");
            parser.add("host_cad allsmith");
            parser.add("host_version v1");
        });
        file.add("resolution um 10");
        file.add("unit um");
        file.around("structure", |structure| {
            for layer in (0..ground.layers.len()).map(Label::Layer) {
                structure.add(format_args!("layer {layer} (type signal)"));
            }
            structure.add(format_args!("boundary ({}) (clearance_class {edge})", outline(ground)));
            write_planes(ground, &nets.to_route, structure);
            structure.append(&contents.keepouts.into_text());
            let vias: String = (0..classes.vias.len()).map(|index| format!(" {}", Label::Via(index))).collect();
            structure.add(format_args!("via{vias}"));
            structure.around("rule", |rule| {
                let usual = &ground.state.board.rules.default;
                rule.add(format_args!("width {}", Um(steps_up(usual.track_width.nm()))));
                rule.add(format_args!("clearance {}", Um(steps_up(usual.clearance.nm()))));
                contents.distances.write(rule);
            });
        });
        file.around("placement", |placement| contents.components.write_places(placement));
        file.around("library", |library| {
            contents.components.write_images(library);
            contents.padstacks.write(library);
            classes.write_vias(library, ground.layers.len());
        });
        file.around("network", |network| {
            contents.components.write_nets(network, nets.count);
            classes.write_rules(network);
        });
        file.around("wiring", |wiring| wiring.append(&contents.wiring.into_text()));
    });
    file.into_text()
}

fn outline(ground: &Ground) -> String {
    let corners = ground.edge.iter().map(|corner| format!(" {}", At(spot(*corner, ground.origin))));
    format!("path pcb 0{}", corners.collect::<String>())
}
