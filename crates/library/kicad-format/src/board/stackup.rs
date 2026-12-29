//! The layers of a board one by one: `(stackup (layer "F.Cu" (type "copper") (thickness 0.035)) …)`.
//!
//! Only the thickness of the copper is kept (D122). Of the rest, everything is listed that KiCad would not assume by
//! itself (A541).

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{CopperLayer, CopperThickness, Layer, Length, limits::MAX_COPPER_THICKNESS};

use super::common::LOCKS;
use crate::{KicadError, left_out::LeftOuts, measures::Editor, reader::List};

const EDITOR: Editor = Editor::Footprints;
const OTHER_THICKNESSES: &str = "thicknesses of layers without copper";

/// What KiCad assumes where nobody has said anything, in `BuildDefaultStackupList`. This one is the thickness of the
/// solder mask.
pub(crate) const MASK: Length = Length::from_um(10);
/// Its two kinds of insulation take turns, beginning at the front.
pub(crate) const INSULATION: [&str; 2] = ["core", "prepreg"];
pub(crate) const MATERIAL: &str = "FR4";
pub(crate) const EPSILON_R: f64 = 4.5;
pub(crate) const LOSS_TANGENT: f64 = 0.02;
pub(crate) const FINISH: &str = "None";

#[derive(Default)]
struct Stackup {
    copper: BTreeMap<CopperLayer, Length>,
    /// From the front.
    insulation: Vec<Length>,
}

/// `copper_layers` is the number that the board has. KiCad drops all others.
pub fn read(
    list: &mut List<'_, '_>,
    copper_layers: u8,
    left_out: &mut LeftOuts,
) -> Result<CopperThickness, KicadError> {
    let mut stackup = Stackup::default();
    let mut known = BTreeSet::new();
    let mut is_copy = false;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "layer" => {
                let layer = item.word()?.raw().parse::<Layer>().ok();
                // Older versions of KiCad could write all layers twice, and only the first ones count for it.
                is_copy |= layer.is_some_and(|layer| !known.insert(layer));
                if !is_copy {
                    stackup.read_layer(&mut item, layer, left_out)?;
                }
            }
            "copper_finish" => {
                if !["", FINISH].contains(&item.word()?.raw()) {
                    left_out.add("surface finishes", &item);
                }
            }
            "dielectric_constraints" => left_out.add_if_set("controlled impedances", &mut item)?,
            "edge_plating" => left_out.add_if_set("plated edges", &mut item)?,
            "edge_connector" => {
                if item.word()?.raw() != "no" {
                    left_out.add("edge connectors", &item);
                }
            }
            // KiCad 10 passes over it, too, because the pads say it themselves.
            "castellated_pads" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let Stackup { copper, insulation } = stackup;
    if insulation.iter().any(|thickness| *thickness != insulation[0]) {
        left_out.add(OTHER_THICKNESSES, list);
    }
    let mut kept = CopperThickness::USUAL;
    for (thickness, is_outer) in [(&mut kept.outer, true), (&mut kept.inner, false)] {
        let layers = CopperLayer::stack(copper_layers).filter(|layer| layer.side().is_some() == is_outer);
        let given: BTreeSet<Length> = layers.map(|layer| *copper.get(&layer).unwrap_or(thickness)).collect();
        if given.len() > 1 {
            left_out.add("different thicknesses of copper, of which the thinnest counts", list);
        }
        *thickness = given.first().copied().unwrap_or(*thickness);
    }
    Ok(kept)
}

impl Stackup {
    /// `layer` is none for insulation, which KiCad only numbers.
    fn read_layer(
        &mut self,
        list: &mut List<'_, '_>,
        layer: Option<Layer>,
        left_out: &mut LeftOuts,
    ) -> Result<(), KicadError> {
        let mut thickness = None;
        let mut is_usual = true;
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "thickness" => {
                    thickness = Some(thickness.unwrap_or(Length::ZERO) + item.length(EDITOR)?);
                    if item.next_word()?.is_some_and(|word| word.is("locked")) {
                        left_out.add(LOCKS, &item);
                    }
                }
                "type" => {
                    let kind = item.word()?.raw();
                    is_usual &= layer.is_some() || kind == INSULATION[self.insulation.len() % INSULATION.len()];
                }
                "material" => is_usual &= item.word()?.raw() == MATERIAL,
                "epsilon_r" => is_usual &= item.number()? == EPSILON_R,
                "loss_tangent" => is_usual &= item.number()? == LOSS_TANGENT,
                "color" => left_out.add("colours of layers", &item),
                "addsublayer" => left_out.add("insulation of several sheets", &item),
                _ => left_out.add_unknown(&item),
            }
        }
        if !is_usual {
            left_out.add("materials of layers", list);
        }
        match (layer, thickness) {
            (Some(Layer::Copper(layer)), Some(thickness)) => {
                if thickness > Length::ZERO && thickness <= MAX_COPPER_THICKNESS {
                    self.copper.insert(layer, thickness);
                } else {
                    let limit = MAX_COPPER_THICKNESS.mm();
                    left_out.add(&format!("thicknesses of copper that are not above 0 or above {limit} mm"), list);
                }
            }
            (Some(Layer::Mask(_)), Some(thickness)) if thickness != MASK => left_out.add(OTHER_THICKNESSES, list),
            (None, thickness) => self.insulation.push(thickness.unwrap_or(Length::ZERO)),
            _ => {}
        }
        Ok(())
    }
}
