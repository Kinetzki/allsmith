//! Components with the room that they take up.

use allsmith_electronics_model::{Angle, Bounds, Footprint, Frame, Layer, Pad, Patch, Point, Side, reading_order};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, PlacedFootprint};

use crate::{Remark, ToolError};

pub struct Part<'a> {
    pub placed: &'a PlacedFootprint,
    /// Its courtyard as seen from the footprint, or its pads and its body when it has none.
    room: Vec<Patch>,
}

/// Each of them once, in the order in which people read their references.
pub fn parts<'a>(state: &'a BoardState, names: &[String], needed: usize) -> Result<Vec<Part<'a>>, ToolError> {
    let mut found = names.iter().map(|name| called(state, name)).collect::<Result<Vec<_>, _>>()?;
    found.sort_by_cached_key(|placed| (reading_order(&placed.reference), placed.owner));
    found.dedup_by_key(|placed| placed.owner);
    if found.len() < needed {
        return Err(ToolError::TooFew { needed, given: found.len() });
    }
    Ok(found.into_iter().map(Part::new).collect())
}

/// What is meant by a reference or by the name of an item. Of several with the same reference it is the component.
pub fn called<'a>(state: &'a BoardState, name: &str) -> Result<&'a PlacedFootprint, ToolError> {
    let missing = || ToolError::NotThere { what: "component", name: name.to_owned() };
    if let Ok(BoardItem::Footprint(owner)) = name.parse() {
        return state.footprint(owner).map(AsRef::as_ref).ok_or_else(missing);
    }
    let wanted = name.to_lowercase();
    let called: Vec<_> = state.footprints.iter().filter(|placed| placed.reference.to_lowercase() == wanted).collect();
    let component = called.iter().find(|placed| matches!(placed.owner, FootprintOwner::Component(_)));
    match (component, &called[..]) {
        (Some(placed), _) | (None, [placed]) => Ok(placed),
        (None, []) => Err(missing()),
        (None, _) => Err(ToolError::Several { name: name.to_owned() }),
    }
}

impl<'a> Part<'a> {
    pub fn new(placed: &'a PlacedFootprint) -> Self {
        Self { placed, room: room(&placed.footprint) }
    }

    /// Around the room that it takes up where it stands.
    pub fn bounds(&self) -> Bounds {
        let frame = self.placed.frame();
        around(&self.room.iter().map(|patch| patch.placed(&frame)).collect::<Vec<_>>())
    }

    /// The same as seen from the footprint, however that is turned.
    pub fn own_bounds(&self) -> Bounds {
        around(&self.room)
    }

    pub fn middle(&self) -> Point {
        self.placed.frame().point(self.own_bounds().center())
    }

    /// Where the footprint has to stand, turned like this, to have its middle here.
    pub fn with_middle_at(&self, middle: Point, angle: Angle) -> Point {
        middle - Frame::on_board(Point::ORIGIN, angle, self.placed.side).point(self.own_bounds().center())
    }

    fn has_courtyard(&self) -> bool {
        self.placed.footprint.drawings.iter().any(|drawing| matches!(drawing.layer, Layer::Courtyard(_)))
    }

    pub fn without_courtyard(&self) -> Option<Remark> {
        (!self.has_courtyard()).then(|| self.remark("has no courtyard, so nothing says what it overlaps"))
    }

    pub fn remark(&self, reason: &str) -> Remark {
        Remark { items: vec![item(self.placed.owner)], what: name(self.placed), reason: reason.to_owned() }
    }
}

pub fn item(owner: FootprintOwner) -> String {
    BoardItem::Footprint(owner).to_string()
}

/// A mounting hole often has no reference.
pub fn name(placed: &PlacedFootprint) -> String {
    if placed.reference.is_empty() { format!("a {}", placed.footprint.name) } else { placed.reference.clone() }
}

fn around(patches: &[Patch]) -> Bounds {
    Bounds::around(patches).unwrap_or(Bounds { min: Point::ORIGIN, max: Point::ORIGIN })
}

fn room(footprint: &Footprint) -> Vec<Patch> {
    let drawn = |layer| {
        let on_layer = footprint.drawings.iter().filter(move |drawing| drawing.layer == layer);
        on_layer.map(|drawing| Patch { core: drawing.shape.path(), radius: 0 })
    };
    let courtyard = [Side::Front, Side::Back].map(|side| drawn(Layer::Courtyard(side)).collect::<Vec<_>>());
    if let Some(courtyard) = courtyard.into_iter().find(|courtyard| !courtyard.is_empty()) {
        return courtyard;
    }
    let pads = footprint.pads.iter().flat_map(|pad| pad.patches().into_iter().chain(Pad::hole_patch(pad)));
    // Its origin counts as well, so that even an empty footprint stands somewhere.
    pads.chain(drawn(Layer::Body(Side::Front))).chain([Patch::disc(Point::ORIGIN, 0)]).collect()
}
