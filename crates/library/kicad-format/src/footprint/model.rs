//! 3D shapes of components.

use allsmith_electronics_model::{Angle, ComponentModel, Length, Ratio, ShapeOrigin};

use crate::{KicadError, left_out::LeftOuts, reader::List};

const MM_PER_INCH: f64 = 25.4;

pub(super) enum Found {
    InKicadsFolder(ComponentModel),
    /// With the path of its file, which is noted as well.
    Elsewhere(String, ComponentModel),
}

/// None for a shape that is hidden, which is noted, and for one that lies elsewhere and has no usable name.
pub(super) fn read(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<Found>, KicadError> {
    let path = list.text()?;
    let mut model = ComponentModel::new("");
    let mut is_hidden = false;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "offset" => model.offset = read_offset(&mut item, 1.0)?,
            // As KiCad 4 wrote it.
            "at" => model.offset = read_offset(&mut item, MM_PER_INCH)?,
            "rotate" => model.rotation = read_xyz(&mut item, "an angle", |degrees| Angle::try_from(degrees).ok())?,
            "scale" => model.scale = read_xyz(&mut item, "a scale", |factor| Ratio::try_from(factor).ok())?,
            "hide" => is_hidden = item.yes()?,
            "opacity" => {
                if item.number()? != 1.0 {
                    left_out.add("transparency of 3D shapes", &item);
                }
            }
            _ => left_out.add_unknown(&item),
        }
    }
    if is_hidden {
        left_out.add("hidden 3D shapes", list);
        return Ok(None);
    }
    if let Some(file) = within_shapes(&path) {
        return Ok(Some(Found::InKicadsFolder(ComponentModel { file, ..model })));
    }
    left_out.add("3D shapes from elsewhere", list);
    let path = path.replace('\\', "/");
    let Some(file) = path.rsplit('/').next().filter(|name| !name.is_empty() && is_plain_name(name)) else {
        return Ok(None);
    };
    let origin = Some(ShapeOrigin::File { source: String::new(), license: String::new() });
    let model = ComponentModel { file: file.to_owned(), origin, ..model };
    Ok(Some(Found::Elsewhere(path, model)))
}

fn read_offset(list: &mut List<'_, '_>, mm_per_unit: f64) -> Result<[Length; 3], KicadError> {
    read_xyz(list, "an offset", |value| Length::try_from(value * mm_per_unit).ok())
}

/// `(xyz 0 0 90)`. The axes are those of the 3D view, where y points up in KiCad too.
fn read_xyz<T: Copy>(
    list: &mut List<'_, '_>,
    what: &str,
    convert: impl Fn(f64) -> Option<T>,
) -> Result<[T; 3], KicadError> {
    let Some(mut xyz) = list.next_list()? else { return Err(list.error(format!("{what} is missing"))) };
    let mut next = || {
        let number = xyz.number()?;
        convert(number).ok_or_else(|| xyz.error(format!("{what} must be a number of ordinary size")))
    };
    Ok([next()?, next()?, next()?])
}

/// The path within KiCad's folder of 3D shapes. None when it leads elsewhere, whatever the way.
fn within_shapes(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let inside = match variable(&path) {
        Some((name, rest)) if is_shapes_folder(name) => rest.strip_prefix('/')?,
        Some(_) => return None,
        // KiCad 4 took these from the same folder.
        None if path.starts_with('/') => return None,
        None => &path,
    };
    let parts: Vec<&str> = inside.split('/').filter(|part| !part.is_empty()).collect();
    (!parts.is_empty() && parts.iter().copied().all(is_plain_name)).then(|| parts.join("/"))
}

/// The name of the variable that a path starts with, and what comes after it.
fn variable(path: &str) -> Option<(&str, &str)> {
    let braces = path.strip_prefix("${").and_then(|rest| rest.split_once('}'));
    braces.or_else(|| path.strip_prefix("$(").and_then(|rest| rest.split_once(')')))
}

/// Every version of KiCad has its own variable, such as `KICAD10_3DMODEL_DIR`. They all mean the same folder.
fn is_shapes_folder(variable: &str) -> bool {
    let version = variable.strip_prefix("KICAD").and_then(|rest| rest.strip_suffix("_3DMODEL_DIR"));
    variable == "KISYS3DMOD" || version.is_some_and(|version| version.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether the name of a file or folder is nothing but that. Windows passes over dots and spaces at the end, so that
/// `.. ` would be the folder above.
fn is_plain_name(name: &str) -> bool {
    let has_meaning = |character: char| character.is_control() || ":*?\"<>|$%".contains(character);
    !name.ends_with(['.', ' ']) && !name.contains(has_meaning)
}
