//! Where footprints lie.

use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Angle, BoardEdit, Caption, Footprint, FootprintEdit, Frame, Length, LibraryRef, LooseFootprint, LooseId, NetName,
    Placement, Point, Side, TextPlace,
};
use allsmith_electronics_state::FootprintOwner;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Resolved, desk::Desk};
use crate::{errors, tool::Outcome};

/// What you leave out stays as it was.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct Place {
    /// Such as `R1`. A footprint without a component also by its `item`, such as `loose:<uuid>`.
    component: String,
    at: Point,
    angle: Option<Angle>,
    side: Option<Side>,
    /// Keeps it from being moved by accident.
    locked: Option<bool>,
}

impl Place {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { component, at, angle, side, locked } = self;
        let component = match desk.owner(&component)? {
            FootprintOwner::Component(component) => component,
            FootprintOwner::Loose(id) => {
                let before = desk.loose(id)?.clone();
                return Ok(draw(LooseFootprint {
                    at,
                    angle: angle.unwrap_or(before.angle),
                    side: side.unwrap_or(before.side),
                    locked: locked.unwrap_or(before.locked),
                    ..before
                }));
            }
        };
        let new = Placement {
            component,
            at,
            angle: Angle::ZERO,
            side: Side::Front,
            locked: false,
            reference_text: None,
            value_text: None,
        };
        let before = desk.board().placement(component).map_or(new, |before| (**before).clone());
        let placement = Placement {
            at,
            angle: angle.unwrap_or(before.angle),
            side: side.unwrap_or(before.side),
            locked: locked.unwrap_or(before.locked),
            ..before
        };
        Ok(BoardEdit::Place { placement })
    }
}

/// Moves, turns, hides or shows the reference or the value of a component. It still goes along with the component. What
/// you leave out stays as it was.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct PlaceText {
    /// Such as `R1`. A footprint without a component also by its `item`, such as `loose:<uuid>`.
    component: String,
    which: Caption,
    at: Option<Point>,
    /// Where it reads to. A text that would stand on its head is turned around.
    angle: Option<Angle>,
    hidden: Option<bool>,
    /// Puts it back to the place that the footprint has for it, before all else.
    #[serde(default)]
    reset: bool,
}

impl PlaceText {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let owner = desk.owner(&self.component)?;
        let footprint = desk.footprint(owner)?;
        match owner {
            FootprintOwner::Component(id) => {
                let waits = || {
                    let name = &self.component;
                    errors::invalid(format!(
                        "{name} has no place on the board yet, so its texts lie beside it. Place it first"
                    ))
                };
                let mut placement = Placement::clone(desk.board().placement(id).ok_or_else(waits)?);
                let (frame, angle) = (placement.frame(), placement.angle);
                let text = self.which.of(&mut placement.reference_text, &mut placement.value_text);
                *text = self.placed(*text, &footprint, &frame, angle);
                Ok(BoardEdit::Place { placement })
            }
            FootprintOwner::Loose(id) => {
                let mut loose = desk.loose(id)?.clone();
                let (frame, angle) = (loose.frame(), loose.angle);
                let text = self.which.of(&mut loose.reference_text, &mut loose.value_text);
                *text = self.placed(*text, &footprint, &frame, angle);
                Ok(draw(loose))
            }
        }
    }

    /// `moved` is where it stands instead of where its footprint has it.
    fn placed(&self, moved: Option<TextPlace>, own: &Footprint, frame: &Frame, angle: Angle) -> Option<TextPlace> {
        let moved = moved.filter(|_| !self.reset);
        if self.at.is_none() && self.angle.is_none() && self.hidden.is_none() {
            return moved;
        }
        let place = moved.unwrap_or(self.which.of(&own.reference_text, &own.value_text).place);
        let mut stands = place.on_board(frame, angle).upright();
        stands.at = self.at.unwrap_or(stands.at);
        stands.angle = self.angle.unwrap_or(stands.angle);
        stands.hidden = self.hidden.unwrap_or(stands.hidden);
        Some(stands.off_board(frame, angle))
    }
}

/// They lie beside the board until they get a place again.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct TakeOff {
    components: Vec<String>,
}

impl TakeOff {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let id = |name: &String| match desk.owner(name)? {
            FootprintOwner::Component(id) => Ok(id),
            FootprintOwner::Loose(id) => {
                Err(errors::invalid(format!("{name} stands for no component, so delete loose:{id} instead")))
            }
        };
        Ok(BoardEdit::TakeOff { components: self.components.iter().map(id).collect::<Outcome<_>>()? })
    }
}

/// How high a component is, from the board to its top. It counts wherever its 3D shape is missing, and for every
/// component with the same footprint.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct SetHeight {
    /// Such as `C1`.
    component: String,
    /// Null when it is not known any more.
    height: Option<Length>,
}

impl SetHeight {
    pub fn resolve(self, desk: &Desk) -> Outcome<Resolved> {
        let footprint = desk.footprint(desk.owner(&self.component)?)?;
        Ok(Resolved::Footprint(footprint.id, FootprintEdit::SetHeight { height: self.height }))
    }
}

/// A footprint without a component, such as a mounting hole.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddFootprint {
    /// Library and name, as search_library returns it.
    footprint: LibraryRef,
    /// Such as `H1`.
    #[serde(default)]
    reference: String,
    at: Point,
    angle: Option<Angle>,
    side: Option<Side>,
    #[serde(default)]
    locked: bool,
    /// The nets of its pads, by their numbers.
    #[serde(default)]
    nets: BTreeMap<String, NetName>,
}

impl AddFootprint {
    pub fn resolve(self, desk: &mut Desk) -> Outcome<BoardEdit> {
        let Self { footprint, reference, at, angle, side, locked, nets } = self;
        nets.values().try_for_each(|net| desk.check_or_add_net(net))?;
        let copy = desk.copy_of(&footprint)?;
        let id = LooseId::new();
        desk.know(&reference, FootprintOwner::Loose(id));
        Ok(draw(LooseFootprint {
            id,
            reference,
            value: String::new(),
            footprint: copy.id,
            at,
            angle: angle.unwrap_or_default(),
            side: side.unwrap_or_default(),
            locked,
            fitted: true,
            presence: copy.presence,
            pads: nets,
            reference_text: None,
            value_text: None,
        }))
    }
}

fn draw(loose: LooseFootprint) -> BoardEdit {
    BoardEdit::Draw { areas: Vec::new(), texts: Vec::new(), drawings: Vec::new(), loose: vec![loose] }
}
