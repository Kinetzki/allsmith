//! Which of KiCad's footprints are so much alike that the 3D shape of one fits on the other (R83, A568).

mod look;
mod names;

use std::collections::BTreeSet;

use allsmith_electronics_model::{ComponentModel, Footprint, LibraryRef, ShapeOrigin};
use allsmith_kicad_format::{Source, read_footprint};
use look::Look;
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    KicadShapes,
    packed::{Damage, Outline, Packed},
};

/// How many are offered.
const MOST: usize = 10;
/// Shapes of KiCad whose mark for the first pin is in the wrong corner. They stand only on their own footprints (A569).
const WRONG_MARK: [&str; 5] = [
    "Package_BGA.3dshapes/Texas_DSBGA-10_1.36x1.86mm_Layout3x4_P0.5mm.step",
    "Package_BGA.3dshapes/Texas_DSBGA-12_1.36x1.86mm_Layout3x4_P0.5mm.step",
    "Package_DFN_QFN.3dshapes/HVQFN-24-1EP_4x4mm_P0.5mm_EP2.1x2.1mm.step",
    "Package_DFN_QFN.3dshapes/QFN-24-1EP_5x5mm_P0.65mm_EP3.6x3.6mm.step",
    "Package_DFN_QFN.3dshapes/TDFN-8_1.4x1.6mm_P0.4mm.step",
];

/// A footprint of KiCad whose 3D shape fits on another one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[ts(export)]
pub struct SimilarPart {
    pub name: LibraryRef,
    /// As it has to stand on the other footprint.
    pub shape: ComponentModel,
    /// Only the pad below the body or its vias differ, so the shape can stand in without anybody being asked (D133).
    pub has_same_body: bool,
    /// Such as two that are both called QFN.
    pub is_same_kind: bool,
}

/// What the packed library notes of a footprint, so that only those are read that could fit.
pub fn outline(footprint: &Footprint) -> Option<Outline> {
    let [shape] = &footprint.models[..] else { return None };
    Look::of(footprint)?.outline(&shape.file)
}

/// The best first. Of the footprints that share a shape only one is among them.
pub fn find(footprint: &Footprint, packed: &Packed, shapes: &KicadShapes) -> Result<Vec<SimilarPart>, Damage> {
    let Some(look) = Look::of(footprint) else { return Ok(Vec::new()) };
    let named = own_shape(footprint);
    let body = named.map(names::of_body);
    let is_there = shapes.lookup();
    let could_fit = |outline: &Outline| {
        look.could_fit(outline)
            && Some(&*outline.shape) != named
            && !WRONG_MARK.contains(&&*outline.shape)
            && is_there(&outline.shape)
    };
    let mut found = Vec::new();
    for library in &packed.index.footprints {
        for item in library.items.iter().filter(|item| item.outline.as_ref().is_some_and(could_fit)) {
            let name = LibraryRef::new(&library.name, &item.name);
            let text = packed.text(item.place)?;
            let read = read_footprint(Source { file: &name.to_string(), text: &text }).map_err(|_| Damage::Damaged)?;
            let other = read.item.part;
            let compared =
                Look::of(&other).and_then(|other| Some((look.fit(&other)?, (look.below - other.below).abs())));
            let (Some((fit, below)), Some(shape)) = (compared, other.models.into_iter().next()) else { continue };
            let has_same_body = body.as_ref().is_some_and(|body| *body == names::of_body(&shape.file));
            let is_same_kind = names::kind(&footprint.name).eq_ignore_ascii_case(names::kind(&name.name));
            let instead_of = named.unwrap_or_default().to_owned();
            let shape = ComponentModel { origin: Some(ShapeOrigin::Similar { instead_of }), ..fit.moved(shape) };
            let rank = (!has_same_body, !is_same_kind, fit.off, below);
            found.push((rank, SimilarPart { name, shape, has_same_body, is_same_kind }));
        }
    }
    found.sort_by(|(one, a), (other, b)| one.cmp(other).then_with(|| a.name.cmp(&b.name)));
    let mut known = BTreeSet::new();
    let first_with_shape = found.into_iter().map(|(_, part)| part).filter(|part| known.insert(part.shape.file.clone()));
    Ok(first_with_shape.take(MOST).collect())
}

/// What the footprint calls its shape itself, even if that of another stands in for it now.
fn own_shape(footprint: &Footprint) -> Option<&str> {
    footprint.models.iter().find_map(|shape| match &shape.origin {
        None => Some(&*shape.file),
        Some(ShapeOrigin::Similar { instead_of }) => Some(&**instead_of).filter(|name| !name.is_empty()),
        Some(ShapeOrigin::File { .. }) => None,
    })
}
