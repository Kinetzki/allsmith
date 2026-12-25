//! 3D shapes of components.

use allsmith_electronics_model::ComponentModel;

use crate::{escapes, write::list::Lists};

const SHAPES_FOLDER: &str = "${KICAD10_3DMODEL_DIR}";

pub(super) fn write(lists: &mut Lists, model: &ComponentModel) {
    // The project keeps the shape itself, which nobody else can reach.
    if model.copy.is_some() {
        lists.leave_out("3D shapes from elsewhere");
        return;
    }
    lists.list("model", |lists| {
        lists.text(&format!("{SHAPES_FOLDER}/{}", escapes::protected(&model.file)));
        let mut write = |name: &'static str, values: [f64; 3]| {
            lists.list(name, |lists| {
                lists.list("xyz", |lists| values.into_iter().for_each(|value| lists.fraction(value)));
            });
        };
        write("offset", model.offset.map(|length| length.mm()));
        write("scale", model.scale.map(f64::from));
        write("rotate", model.rotation.map(|angle| angle.degrees()));
    });
}
