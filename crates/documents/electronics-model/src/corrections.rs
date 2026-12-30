//! Corrects a project's copies of symbols and footprints, row by row of the tables in which people check them (D46).

use std::collections::BTreeMap;

use allsmith_doc_checks::{Check, DocError, Within, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    Angle, ComponentModel, Footprint, Layer, LayerSet, Length, Mount, Pad, PadKind, PadShape, Pin, PinKind, Point,
    ShapeOrigin, ShapePlace, Side, Size, Symbol, check, limits::MAX_SHAPES,
};

/// One correction of a symbol. Those of one change apply together or not at all.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum SymbolEdit {
    /// All pins that have this number before the change. Other units can share it.
    SetPin {
        number: String,
        pin: PinRow,
    },
    SetTexts {
        prefix: String,
        value: String,
        description: String,
        datasheet: String,
    },
}

/// What a table shows of a pin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PinRow {
    pub number: String,
    #[serde(default)]
    pub name: String,
    pub kind: PinKind,
}

impl From<&Pin> for PinRow {
    fn from(pin: &Pin) -> Self {
        Self { number: pin.number.clone(), name: pin.name.clone(), kind: pin.kind }
    }
}

/// One correction of a footprint. Those of one change apply together or not at all.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum FootprintEdit {
    /// `index` counts from 0, because several pads can have the same number.
    SetPad {
        index: usize,
        pad: PadRow,
    },
    /// Of the tallest part above the board. None when nobody knows it.
    SetHeight {
        height: Option<Length>,
    },
    SetDescription {
        description: String,
    },
    /// `index` counts the 3D shapes from 0, as the edits before have left them.
    PlaceShape {
        index: usize,
        place: ShapePlace,
    },
    RemoveShape {
        index: usize,
    },
    /// Only one from a file has a source and a license (A580).
    DescribeShape {
        index: usize,
        source: String,
        license: String,
    },
    /// Never comes from outside, because the project needs its copy of the file first.
    #[serde(skip)]
    AddShape {
        shape: ComponentModel,
    },
}

/// What a table shows of a pad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PadRow {
    #[serde(default)]
    pub number: String,
    pub at: Point,
    pub size: Size,
    #[serde(default)]
    pub angle: Angle,
    /// None for a pad on the surface.
    #[serde(default)]
    pub hole: Option<Size>,
}

impl From<&Pad> for PadRow {
    fn from(pad: &Pad) -> Self {
        let Pad { number, at, angle, shape, hole, .. } = pad;
        Self { number: number.clone(), at: *at, size: shape.size(), angle: *angle, hole: *hole }
    }
}

/// Pins that have another number now, from the old one to the new.
pub type Renumbered = BTreeMap<String, String>;

pub fn corrected_symbol(symbol: &Symbol, edits: &[SymbolEdit]) -> Result<(Symbol, Renumbered), DocError> {
    let mut symbol = symbol.clone();
    // Numbers in edits are those before the change, so that two pins can trade theirs.
    let mut rows: BTreeMap<&str, &PinRow> = BTreeMap::new();
    for (index, edit) in edits.iter().enumerate() {
        match edit {
            SymbolEdit::SetPin { number, pin } => {
                let is_there = symbol.pins().any(|pin| pin.number == *number);
                if !is_there {
                    return Err(no_such("pin", number)).within_item("edits", index);
                }
                rows.insert(number, pin);
            }
            SymbolEdit::SetTexts { prefix, value, description, datasheet } => {
                symbol.prefix.clone_from(prefix);
                symbol.value.clone_from(value);
                symbol.description.clone_from(description);
                symbol.datasheet.clone_from(datasheet);
            }
        }
    }
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    for pin in symbol.units.iter_mut().flat_map(|unit| &mut unit.pins) {
        let old = pin.number.clone();
        if let Some(PinRow { number, name, kind }) = rows.get(old.as_str()) {
            pin.number.clone_from(number);
            pin.name.clone_from(name);
            pin.kind = *kind;
        }
        let owner = owners.entry(pin.number.clone()).or_insert_with(|| old.clone());
        if *owner != old {
            return Err(invalid("edits", format!("two pins would have the number {}", pin.number)));
        }
    }
    check::symbol(&symbol)?;
    let renumbered = rows.into_iter().filter(|(old, row)| **old != row.number);
    Ok((symbol, renumbered.map(|(old, row)| (old.to_owned(), row.number.clone())).collect()))
}

pub fn corrected_footprint(footprint: &Footprint, edits: &[FootprintEdit]) -> Result<Footprint, DocError> {
    let mut footprint = footprint.clone();
    for (place, edit) in edits.iter().enumerate() {
        match edit {
            FootprintEdit::SetPad { index, pad } => {
                let known = footprint.pads.get_mut(*index).ok_or_else(|| no_such("pad", &index.to_string()));
                known.and_then(|known| set_pad(known, pad)).within_item("edits", place)?;
                footprint.mount = mount_after(footprint.mount, &footprint.pads);
            }
            FootprintEdit::SetHeight { height } => footprint.height = *height,
            FootprintEdit::SetDescription { description } => footprint.description.clone_from(description),
            FootprintEdit::PlaceShape { index, place: wanted } => {
                let known = shape_at(&mut footprint, *index);
                known.and_then(|known| place_shape(known, wanted)).within_item("edits", place)?;
            }
            FootprintEdit::RemoveShape { index } => {
                shape_at(&mut footprint, *index).within_item("edits", place)?;
                footprint.models.remove(*index);
            }
            FootprintEdit::DescribeShape { index, source, license } => {
                let origin = ShapeOrigin::File { source: source.clone(), license: license.clone() };
                let known = shape_at(&mut footprint, *index);
                known.and_then(|known| describe_shape(known, origin)).within_item("edits", place)?;
            }
            FootprintEdit::AddShape { shape } => {
                check::at_most("3D shapes on a footprint", footprint.models.len() + 1, MAX_SHAPES)?;
                footprint.models.push(shape.clone());
            }
        }
    }
    check::footprint(&footprint)?;
    Ok(footprint)
}

fn shape_at(footprint: &mut Footprint, index: usize) -> Result<&mut ComponentModel, DocError> {
    footprint.models.get_mut(index).ok_or_else(|| no_such("3D shape", &index.to_string()))
}

fn describe_shape(shape: &mut ComponentModel, origin: ShapeOrigin) -> Check {
    if !matches!(shape.origin, Some(ShapeOrigin::File { .. })) {
        return Err(invalid("index", "this 3D shape is KiCad's, and only one from a file has a source and a license"));
    }
    check::shape_origin(&origin)?;
    shape.origin = Some(origin);
    Ok(())
}

fn place_shape(shape: &mut ComponentModel, place: &ShapePlace) -> Check {
    check::shape_place(place).within("place")?;
    *shape = shape.clone().placed(place);
    Ok(())
}

fn set_pad(pad: &mut Pad, row: &PadRow) -> Check {
    let PadRow { number, at, size, angle, hole } = row;
    if *size != pad.shape.size() {
        pad.shape = resized(&pad.shape, *size).ok_or_else(|| {
            invalid("pad.size", "the shape of this pad is drawn, so its size cannot be corrected with two numbers")
        })?;
    }
    if hole.is_some() != pad.hole.is_some() {
        (pad.kind, pad.layers) = kind_and_layers(hole.is_some());
        // The offset is that of the copper from the hole.
        pad.offset = Point::ORIGIN;
    }
    pad.number.clone_from(number);
    (pad.at, pad.angle, pad.hole) = (*at, *angle, *hole);
    Ok(())
}

/// A pad of the same form. None if somebody drew it.
fn resized(shape: &PadShape, size: Size) -> Option<PadShape> {
    Some(match shape {
        PadShape::Circle { .. } if size.width == size.height => PadShape::Circle { diameter: size.width },
        PadShape::Circle { .. } | PadShape::Oval { .. } => PadShape::Oval { size },
        PadShape::Rectangle { .. } => PadShape::Rectangle { size },
        PadShape::Rounded { size: old, radius } => {
            let largest = size.smaller().nm() / 2;
            let radius = match old.smaller().nm() {
                0 => 0,
                side => (i128::from(radius.nm()) * i128::from(size.smaller().nm()) / i128::from(side)) as i64,
            };
            PadShape::Rounded { size, radius: Length::from_nm(radius.clamp(0, largest.max(0))) }
        }
        PadShape::Custom { .. } => return None,
    })
}

fn kind_and_layers(has_hole: bool) -> (PadKind, LayerSet) {
    let of = |layers: &[Layer]| layers.iter().copied().collect::<LayerSet>();
    if has_hole {
        let masks = of(&[Layer::Mask(Side::Front), Layer::Mask(Side::Back)]);
        return (PadKind::Through, LayerSet::ALL_COPPER.and(masks));
    }
    let front = Side::Front;
    (PadKind::Surface, of(&[Layer::Copper(front.copper()), Layer::Mask(front), Layer::Paste(front)]))
}

/// Only says something else when its pads leave no doubt.
fn mount_after(mount: Mount, pads: &[Pad]) -> Mount {
    let has = |kind| pads.iter().any(|pad| pad.kind == kind);
    match mount {
        Mount::Surface if !has(PadKind::Surface) && has(PadKind::Through) => Mount::ThroughHole,
        Mount::ThroughHole if !has(PadKind::Through) && has(PadKind::Surface) => Mount::Surface,
        same => same,
    }
}

fn no_such(what: &'static str, id: &str) -> DocError {
    DocError::NotFound { what, id: id.to_owned() }
}
