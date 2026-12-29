//! The layers of a board one by one. Without them, KiCad assumes thicker copper inside than we do (F114). Everything else
//! is written as it would assume it by itself (A541).

use allsmith_electronics_model::{Board, CopperLayer, Layer, Length, Side};

use crate::{
    board::stackup::{EPSILON_R, FINISH, INSULATION, LOSS_TANGENT, MASK, MATERIAL},
    write::list::Lists,
};

pub fn write(lists: &mut Lists, board: &Board) {
    let insulation = insulation(board);
    lists.list("stackup", |lists| {
        write_outside(lists, Side::Front);
        for (index, layer) in CopperLayer::stack(board.copper_layers).enumerate() {
            if let Some(before) = index.checked_sub(1) {
                let kind = INSULATION[before % INSULATION.len()];
                write_layer(lists, &format!("dielectric {index}"), kind, |lists| {
                    lists.measured("thickness", insulation);
                    lists.named("material", MATERIAL);
                    lists.list("epsilon_r", |lists| lists.fraction(EPSILON_R));
                    lists.list("loss_tangent", |lists| lists.fraction(LOSS_TANGENT));
                });
            }
            let thickness = board.copper_thickness.on(layer);
            write_layer(lists, &layer.to_string(), "copper", |lists| lists.measured("thickness", thickness));
        }
        write_outside(lists, Side::Back);
        lists.named("copper_finish", FINISH);
        lists.flag("dielectric_constraints", false);
    });
}

/// What covers the copper, from front to back.
fn write_outside(lists: &mut Lists, side: Side) {
    let mut layers =
        [(Layer::Print(side), "Silk Screen"), (Layer::Paste(side), "Solder Paste"), (Layer::Mask(side), "Solder Mask")];
    let place = match side {
        Side::Front => "Top",
        Side::Back => {
            layers.reverse();
            "Bottom"
        }
    };
    for (layer, kind) in layers {
        write_layer(lists, &layer.to_string(), &format!("{place} {kind}"), |lists| {
            if layer == Layer::Mask(side) {
                lists.measured("thickness", MASK);
            }
        });
    }
}

fn write_layer(lists: &mut Lists, name: &str, kind: &str, contents: impl FnOnce(&mut Lists)) {
    lists.list("layer", |lists| {
        lists.text(name);
        lists.named("type", kind);
        contents(lists);
    });
}

/// Of each layer between two of copper, so that all layers add up to the board. A file can hold a board that is thinner
/// than its copper, and nothing is left for them then.
fn insulation(board: &Board) -> Length {
    let left = board.thickness - board.copper_thickness.total(board.copper_layers) - MASK - MASK;
    Length::from_nm(left.max(Length::ZERO).nm() / i64::from(board.copper_layers - 1))
}
