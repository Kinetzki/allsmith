//! 3D shapes of components.

use allsmith_electronics_model::ComponentModel;

use crate::{
    escapes,
    write::{list::Lists, shapes::ShapeFolder},
};

const SHAPES_FOLDER: &str = "${KICAD10_3DMODEL_DIR}";

/// By its name in KiCad's folder, because nobody but allsmith finds the copy that the project keeps. A shape from
/// anywhere else is not in that folder, but in `shapes`.
pub(super) fn write(lists: &mut Lists, model: &ComponentModel, shapes: &ShapeFolder) {
    let path = if model.is_from_file() {
        let Some(file) = shapes.file_of(model) else { return lists.leave_out("3D shapes from elsewhere") };
        format!("{}/{file}", shapes.path)
    } else {
        format!("{SHAPES_FOLDER}/{}", model.file)
    };
    lists.list("model", |lists| {
        lists.text(&escapes::protected(&path));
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
