//! Where footprints lie.

use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Angle, BoardEdit, FootprintEdit, Length, LibraryRef, LooseFootprint, LooseId, NetName, Placement, Point, Side,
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
