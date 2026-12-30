//! 3D shapes of components.

use allsmith_electronics_model::{ComponentModel, ShapeOrigin};

use crate::{escapes, write::list::Lists};

const SHAPES_FOLDER: &str = "${KICAD10_3DMODEL_DIR}";

/// By its name in KiCad's folder, because nobody but allsmith finds the copy that the project keeps. A shape from
/// anywhere else is not in that folder.
pub(super) fn write(lists: &mut Lists, model: &ComponentModel) {
    if matches!(model.origin, Some(ShapeOrigin::File { .. })) {
        return lists.leave_out("3D shapes from elsewhere");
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
