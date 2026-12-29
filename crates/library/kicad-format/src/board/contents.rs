//! Collects what a board holds, list by list.

use allsmith_electronics_model::{Board, BoardId, Layer, limits::MAX_COMPONENTS};

use super::{
    area,
    common::Common,
    drawing::{self, Drawn},
    footprint,
    items::{Found, Items},
    layers,
    nets::Nets,
    setup::Setup,
    text::{self, Written},
    track,
    variables::Variables,
    via,
};
use crate::{KicadError, left_out::LeftOuts, reader::List, settings::Settings};

/// What a board can hold and allsmith has no place for.
const UNKNOWN: [(&str, &str); 10] = [
    ("barcode", "barcodes"),
    ("dimension", "dimensions"),
    ("embedded_files", "embedded files"),
    ("generated", "patterns for tuned lengths"),
    ("group", "groups"),
    ("image", "pictures"),
    ("point", "points"),
    ("table", "tables"),
    ("target", "targets"),
    ("variants", "variants"),
];

pub struct Contents<'s> {
    pub variables: Variables<'s>,
    pub common: Common,
    pub items: Items,
}

impl<'s> Contents<'s> {
    pub fn new(settings: &'s Settings) -> Self {
        let usual = Board::new(BoardId::new(), "", None);
        let common = Common {
            is_ours: false,
            setup: Setup::new(usual.thickness),
            copper_layers: usual.copper_layers,
            nets: Nets::default(),
            left_out: LeftOuts::default(),
        };
        Self { variables: Variables::new(&settings.variables), common, items: Items::default() }
    }

    /// The layers, the nets and the values of variables come before everything that needs them.
    pub fn read(&mut self, list: &mut List<'_, '_>, format: u32) -> Result<(), KicadError> {
        let Self { variables, common, items } = self;
        let line = list.line();
        match list.name() {
            "general" => common.setup.read_general(list, &mut common.left_out)?,
            "layers" => common.copper_layers = layers::read(list, &mut common.left_out)?,
            "setup" => common.setup.read(list, common.copper_layers, &mut common.left_out)?,
            "title_block" => {
                variables.read_title_block(list)?;
                common.left_out.add("title blocks", list);
            }
            "property" => {
                variables.read_property(list)?;
                common.left_out.add("variables of the board", list);
            }
            "net" => common.nets.read_entry(list)?,
            "footprint" => {
                footprint::read(list, format, variables, common, items)?;
                list.at_most(MAX_COMPONENTS, items.footprints.len(), "footprints")?;
            }
            "segment" | "arc" => {
                let pieces = track::read(list, common)?;
                items.tracks.extend(pieces.tracks.into_iter().map(|item| Found { item, line }));
                pieces.opening.into_iter().for_each(|opening| items.add_drawing(opening, None, line));
            }
            "via" => items.vias.push(Found { item: via::read(list, common)?, line }),
            "zone" => {
                let zone = area::read(list, common)?;
                items.areas.extend(zone.area.map(|item| Found { item, line }));
                zone.drawings.into_iter().for_each(|drawing| items.add_drawing(drawing, None, line));
            }
            "gr_line" | "gr_arc" | "gr_circle" | "gr_rect" | "gr_poly" | "gr_curve" => {
                let Drawn { drawings, net } = drawing::read(list, common)?;
                for drawing in drawings {
                    match drawing.layer {
                        Layer::Edge => items.edge.push(Found { item: drawing.shape, line }),
                        layer => items.add_drawing(drawing, net.clone().filter(|_| layer.copper().is_some()), line),
                    }
                }
            }
            "gr_text" | "gr_text_box" => {
                let read = if list.name() == "gr_text" { text::read } else { text::read_box };
                let Written { text, drawings } = read(list, variables, &mut common.left_out)?;
                text.into_iter().for_each(|text| items.add_text(text, line));
                drawings.into_iter().for_each(|drawing| items.add_drawing(drawing, None, line));
            }
            "embedded_fonts" => common.left_out.add_if_set("embedded fonts", list)?,
            "paper" => {}
            name => match UNKNOWN.iter().find(|(unknown, _)| *unknown == name) {
                Some((_, what)) => common.left_out.add(what, list),
                None => common.left_out.add_unknown(list),
            },
        }
        Ok(())
    }
}
