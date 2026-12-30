use allsmith_doc_model::{Color, Material};
use allsmith_fasteners::{SIZES, ScrewSize, SocketHead, StandardKind};
use allsmith_sketch_tools::ToolError;

use crate::{
    Template, TemplateError,
    drawing::Drawing,
    steps::{CUT, JOIN, NEW, Steps},
};

const MAX_LENGTH: f64 = 1000.0;
/// A brass that is not mistaken for steel.
const BRASS: Color = Color([0xc8, 0xa3, 0x50]);

/// The steps of a standard part around the vertical axis (A862). The origin lies where it touches what it is put on: a
/// screw goes down from there and has its head above, only a countersunk one ends there. An insert goes down as well,
/// and everything else stands on it.
///
/// Shanks are plain and as wide as their thread, holes with a thread too. So a screw fits into its nut without
/// touching it (A741).
pub fn standard(kind: StandardKind, size: &str, length: Option<f64>) -> Result<Template, TemplateError> {
    let made_in = |size: &&ScrewSize| kind.is_made_in(size);
    let Some(size) = ScrewSize::named(size).filter(made_in) else {
        let names: Vec<_> = SIZES.iter().filter(made_in).map(|size| size.name).collect();
        return Err(refused("size", format!("has to be one of {} for {}", names.join(", "), a(kind))));
    };
    let length = checked(kind, size, length)?;
    let steps = steps(kind, size, length.unwrap_or_default())
        .map_err(|error| refused("size", error.to_string()))?
        .ok_or_else(|| refused("size", format!("is not one in which {} is made", a(kind))))?;
    let (color, material) = match kind {
        StandardKind::Insert => (Some(BRASS), "Brass"),
        _ => (None, "Steel"),
    };
    Ok(Template { name: name(kind, size, length), color, material: Material::listed(material), features: steps.0 })
}

/// Such as `Cap screw M3 × 10 (ISO 4762)` (A743).
fn name(kind: StandardKind, size: &ScrewSize, length: Option<f64>) -> String {
    let length = length.or(size.insert.filter(|_| kind == StandardKind::Insert).map(|insert| insert.length));
    let length = length.map(|length| format!(" × {length}")).unwrap_or_default();
    let norm = kind.norm().map(|norm| format!(" ({norm})")).unwrap_or_default();
    format!("{} {}{length}{norm}", kind.title(), size.name)
}

/// The kind in a sentence.
fn a(kind: StandardKind) -> String {
    let title = kind.title().to_lowercase();
    let article = if title.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    format!("{article} {title}")
}

fn checked(kind: StandardKind, size: &ScrewSize, length: Option<f64>) -> Result<Option<f64>, TemplateError> {
    if !kind.has_length() {
        let reason = format!("cannot be chosen, {} has one length for each size", a(kind));
        return length.map_or(Ok(None), |_| Err(refused("length", reason)));
    }
    let length = length.ok_or_else(|| refused("length", format!("is needed for {}", a(kind))))?;
    if !(length > 0.0 && length <= MAX_LENGTH) {
        return Err(refused("length", format!("has to be above 0 and at most {MAX_LENGTH} mm")));
    }
    match size.countersunk.filter(|head| kind == StandardKind::CountersunkScrew && length <= head.height) {
        Some(head) => Err(refused("length", format!("has to be above {} mm, which its head alone has", head.height))),
        None => Ok(Some(length)),
    }
}

/// None if there is no such part.
fn steps(kind: StandardKind, size: &ScrewSize, length: f64) -> Result<Option<Steps>, ToolError> {
    let mut steps = Steps::default();
    let shank = |steps: &mut Steps| steps.down("Shank", Drawing::at(0.0).circle(size.diameter), length, NEW);
    let socket = |steps: &mut Steps, head: &SocketHead, top: f64| {
        steps.down("Socket", Drawing::at(top).hexagon(head.socket)?, head.socket_depth, CUT);
        Ok(())
    };
    match kind {
        StandardKind::CapScrew => {
            shank(&mut steps);
            steps.up("Head", Drawing::at(0.0).circle(size.cap.diameter), size.cap.height, JOIN);
            socket(&mut steps, &size.cap, size.cap.height)?;
        }
        StandardKind::ButtonHeadScrew => {
            let Some(button) = size.button else { return Ok(None) };
            shank(&mut steps);
            steps.round("Head", Drawing::dome(&button), JOIN);
            socket(&mut steps, &button.head, button.head.height)?;
        }
        StandardKind::CountersunkScrew => {
            let Some(head) = size.countersunk else { return Ok(None) };
            shank(&mut steps);
            steps.round("Head", Drawing::cone(&head, size.diameter), JOIN);
            socket(&mut steps, &head, 0.0)?;
        }
        StandardKind::HexagonScrew => {
            shank(&mut steps);
            steps.up("Head", Drawing::at(0.0).hexagon(size.hexagon.width)?, size.hexagon.height, JOIN);
        }
        StandardKind::Nut => {
            let outline = Drawing::at(0.0).hexagon(size.nut.width)?.circle(size.diameter);
            steps.up("Nut", outline, size.nut.height, NEW);
        }
        StandardKind::Washer => {
            let outline = Drawing::at(0.0).circle(size.washer.diameter).circle(size.washer.hole);
            steps.up("Washer", outline, size.washer.thickness, NEW);
        }
        StandardKind::Insert => {
            let Some(insert) = size.insert else { return Ok(None) };
            let outline = Drawing::at(0.0).circle(insert.diameter).circle(size.diameter);
            steps.down("Insert", outline, insert.length, NEW);
        }
        StandardKind::Standoff => {
            let Some(width) = size.standoff else { return Ok(None) };
            steps.up("Standoff", Drawing::at(0.0).hexagon(width)?.circle(size.diameter), length, NEW);
        }
    }
    Ok(Some(steps))
}

fn refused(field: &'static str, reason: String) -> TemplateError {
    TemplateError { field, reason }
}
