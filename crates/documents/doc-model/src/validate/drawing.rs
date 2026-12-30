//! Checks on sheets, views, dimensions and notes.

use super::{
    assembly::model_shape,
    links::Links,
    values::{Check, Within, ensure, invalid, length, optional_name, point, shape_ref, text, unique_ids},
};
use crate::{
    Dimension, DimensionKind, DimensionTarget, DimensionTolerance, DocError, Drawing, DrawingView, InstanceId, Member,
    ModelRef, Note, NoteKind, Project, ShapeKind, Sheet, TitleBlock, ViewId, ViewKind,
    limits::{MAX_LENGTH_MM, MAX_NOTE_CHARS, MAX_NOTE_LINES, MAX_ROUGHNESS, MIN_ROUGHNESS},
    lookup,
};

/// A sheet shows no tolerance finer than this, in millimetres or degrees.
const FINEST_TOLERANCE: f64 = 0.001;

pub(crate) fn drawing(project: &Project, drawing: &Drawing, links: Links) -> Check {
    sheet(&drawing.sheet).within("sheet")?;
    title_block(&drawing.title_block).within("title_block")?;
    unique_ids("views", &drawing.views)?;
    unique_ids("dimensions", &drawing.dimensions)?;
    unique_ids("notes", &drawing.notes)?;
    for (index, item) in drawing.views.iter().enumerate() {
        view(project, drawing, item, links).within_item("views", index)?;
    }
    for (index, item) in drawing.dimensions.iter().enumerate() {
        dimension(project, drawing, item, links).within_item("dimensions", index)?;
    }
    for (index, item) in drawing.notes.iter().enumerate() {
        note(project, drawing, item, links).within_item("notes", index)?;
    }
    Ok(())
}

pub(crate) fn sheet(sheet: &Sheet) -> Check {
    length("width", sheet.width)?;
    length("height", sheet.height)?;
    ensure(sheet.scale > 0.0 && sheet.scale <= 1000.0, "scale", "must be above 0 and at most 1000")
}

pub(crate) fn title_block(block: &TitleBlock) -> Check {
    let TitleBlock { title, number, revision, author, date, material, tolerances } = block;
    text("title", title)?;
    text("number", number)?;
    text("revision", revision)?;
    text("author", author)?;
    text("date", date)?;
    text("material", material)?;
    text("tolerances", tolerances)
}

/// `drawing` may hold an older version of the view with the same id.
pub(crate) fn view(project: &Project, drawing: &Drawing, view: &DrawingView, links: Links) -> Check {
    optional_name("name", &view.name)?;
    point("position", &view.position)?;
    match &view.kind {
        ViewKind::Base { model, direction: _, exploded } => {
            ensure((0.0..=1.0).contains(exploded), "kind.exploded", "must be between 0 and 1")?;
            let is_assembly = matches!(model, ModelRef::Assembly(_));
            ensure(is_assembly || *exploded == 0.0, "kind.exploded", "is only for a view of an assembly")?;
            if links == Links::Live {
                match model {
                    ModelRef::Part(id) => lookup::find(&project.parts, *id).map(drop)?,
                    ModelRef::Assembly(id) => lookup::find(&project.assemblies, *id).map(drop)?,
                }
            }
        }
        ViewKind::Projected { parent, side: _ } => descends_from_another(drawing, view.id, *parent)?,
        ViewKind::Section { parent, origin, normal } => {
            descends_from_another(drawing, view.id, *parent)?;
            point("kind.origin", origin)?;
            point("kind.normal", normal)?;
            let length = normal.iter().map(|value| value * value).sum::<f64>().sqrt();
            ensure(length > 1e-9, "kind.normal", "must not be zero")?;
        }
    }
    part_numbers(project, drawing, view)
}

/// Those that the view had before stay, also when their instance is gone. Otherwise nobody could edit it any more.
fn part_numbers(project: &Project, drawing: &Drawing, view: &DrawingView) -> Check {
    let Some(places) = &view.part_numbers else { return Ok(()) };
    places.iter().try_for_each(|(instance, place)| point(&format!("part_numbers.{instance}"), place))?;

    let model = shown_by(drawing, &view.kind)?;
    let before = drawing.views.iter().find(|before| before.id == view.id);
    let before = before.filter(|before| shown_by(drawing, &before.kind).is_ok_and(|shown| shown == model));
    let before = before.and_then(|before| before.part_numbers.as_ref());
    let is_new = |instance: &&InstanceId| before.is_none_or(|before| !before.contains_key(instance));
    if before.is_some() && !places.keys().any(|instance| is_new(&instance)) {
        return Ok(());
    }
    let ModelRef::Assembly(assembly) = model else {
        return Err(invalid("part_numbers", "is only for a view of an assembly"));
    };
    let assembly = lookup::find(&project.assemblies, assembly)?;
    let mut new = places.keys().filter(is_new);
    new.try_for_each(|instance| lookup::find(&assembly.instances, *instance).map(drop))
}

fn descends_from_another(drawing: &Drawing, view: ViewId, parent: ViewId) -> Check {
    let mut ancestor = parent;
    for _ in 0..=drawing.views.len() {
        if ancestor == view {
            break;
        }
        match &lookup::find(&drawing.views, ancestor)?.kind {
            ViewKind::Base { .. } => return Ok(()),
            ViewKind::Projected { parent, .. } | ViewKind::Section { parent, .. } => ancestor = *parent,
        }
    }
    Err(invalid("kind.parent", "must not lead back to the view itself"))
}

pub(crate) fn dimension(project: &Project, drawing: &Drawing, dimension: &Dimension, links: Links) -> Check {
    lookup::find(&drawing.views, dimension.view)?;
    point("text_at", &dimension.text_at)?;
    let target =
        |field: &str, target: &DimensionTarget| shape_in_view(project, drawing, dimension.view, field, target, links);
    dimension_kind(&dimension.kind, target).within("kind")?;
    match &dimension.tolerance {
        Some(limits) => tolerance(&dimension.kind, limits).within("tolerance"),
        None => Ok(()),
    }
}

fn tolerance(kind: &DimensionKind, tolerance: &DimensionTolerance) -> Check {
    let (most, unit) = match kind {
        DimensionKind::Angle { .. } => (360.0, "degrees"),
        _ => (MAX_LENGTH_MM, "mm"),
    };
    match *tolerance {
        DimensionTolerance::Both { value } if !(FINEST_TOLERANCE..=most).contains(&value) => {
            Err(invalid("value", format!("must be at least {FINEST_TOLERANCE} and at most {most} {unit}")))
        }
        DimensionTolerance::Both { .. } => Ok(()),
        DimensionTolerance::Limits { upper, lower } => {
            for (field, value) in [("upper", upper), ("lower", lower)] {
                if value.is_nan() || value.abs() > most {
                    return Err(invalid(field, format!("must be a number between -{most} and {most} {unit}")));
                }
            }
            // Leaves room for how numbers such as 0.3 are stored.
            let is_apart = upper - lower >= FINEST_TOLERANCE * 0.999;
            ensure(is_apart, "upper", "must be above lower by at least 0.001")
        }
        DimensionTolerance::Fit { .. } => {
            let has_fits = matches!(
                kind,
                DimensionKind::Linear { .. } | DimensionKind::Diameter { .. } | DimensionKind::Hole { .. }
            );
            ensure(has_fits, "code", "is only for a length, a diameter or a hole")
        }
    }
}

fn dimension_kind(kind: &DimensionKind, target: impl Fn(&str, &DimensionTarget) -> Check) -> Check {
    match kind {
        DimensionKind::Linear { a, b: None } => {
            target("a", a)?;
            ensure(a.shape.kind == ShapeKind::Edge, "a.shape", "must be an edge")
        }
        DimensionKind::Linear { a, b: Some(b) } | DimensionKind::Angle { a, b } => {
            target("a", a)?;
            target("b", b)?;
            ensure(a != b, "b", "must be different from a")
        }
        DimensionKind::Radial { edge: round }
        | DimensionKind::Diameter { edge: round }
        | DimensionKind::Hole { edge: round } => target("edge", round),
    }
}

pub(crate) fn note(project: &Project, drawing: &Drawing, note: &Note, links: Links) -> Check {
    point("at", &note.at)?;
    note_kind(&note.kind).within("kind")?;
    let Some(view) = note.view else {
        return ensure(note.on.is_none(), "view", "is required for a note that points to an edge or face");
    };
    lookup::find(&drawing.views, view)?;
    match &note.on {
        Some(on) => shape_in_view(project, drawing, view, "on", on, links),
        None => Ok(()),
    }
}

fn note_kind(kind: &NoteKind) -> Check {
    match kind {
        NoteKind::Text { text } => {
            ensure(!text.trim().is_empty(), "text", "must not be empty")?;
            if text.chars().count() <= MAX_NOTE_CHARS && text.lines().count() <= MAX_NOTE_LINES {
                return Ok(());
            }
            let most = format!("must have at most {MAX_NOTE_CHARS} characters in at most {MAX_NOTE_LINES} lines");
            Err(invalid("text", most))
        }
        NoteKind::Surface { removal: _, ra } if (MIN_ROUGHNESS..=MAX_ROUGHNESS).contains(ra) => Ok(()),
        NoteKind::Surface { .. } => Err(invalid("ra", format!("must be from {MIN_ROUGHNESS} to {MAX_ROUGHNESS} µm"))),
    }
}

fn shape_in_view(
    project: &Project,
    drawing: &Drawing,
    view: ViewId,
    field: &str,
    target: &DimensionTarget,
    links: Links,
) -> Check {
    match links {
        Links::Live => live_target(project, shown_model(drawing, view)?, field, target),
        Links::MayBeBroken => shape_ref(&format!("{field}.shape"), &target.shape, &[ShapeKind::Face, ShapeKind::Edge]),
    }
}

fn live_target(project: &Project, model: ModelRef, field: &str, target: &DimensionTarget) -> Check {
    let shown = match (model, target.instance) {
        (ModelRef::Part(part), None) => Member::Part(part),
        (ModelRef::Assembly(assembly), Some(instance)) => {
            let assembly = lookup::find(&project.assemblies, assembly)?;
            lookup::find(&assembly.instances, instance)?.member
        }
        (ModelRef::Part(_), Some(_)) => {
            return Err(invalid(format!("{field}.instance"), "must be left out when the view shows a part"));
        }
        (ModelRef::Assembly(_), None) => {
            return Err(invalid(format!("{field}.instance"), "is required when the view shows an assembly"));
        }
    };
    model_shape(project, shown, &format!("{field}.shape"), &target.shape, Links::Live)
}

/// The model of the base view that `view` comes from.
fn shown_model(drawing: &Drawing, view: ViewId) -> Result<ModelRef, DocError> {
    shown_by(drawing, &lookup::find(&drawing.views, view)?.kind)
}

/// What a view of this kind would show.
fn shown_by(drawing: &Drawing, kind: &ViewKind) -> Result<ModelRef, DocError> {
    let mut kind = kind;
    for _ in 0..=drawing.views.len() {
        match kind {
            ViewKind::Base { model, .. } => return Ok(*model),
            ViewKind::Projected { parent, .. } | ViewKind::Section { parent, .. } => {
                kind = &lookup::find(&drawing.views, *parent)?.kind;
            }
        }
    }
    Err(invalid("view", "does not lead to a base view"))
}
