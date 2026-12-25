use allsmith_electronics_model::{Angle, Length, PinKind, Point, Size};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A part as its data sheet describes it, seen from above, in millimetres and with y pointing up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DescribedPart {
    /// Such as `TPS62130`.
    pub name: String,
    /// The letters in front of the number in references.
    #[serde(default = "usual_prefix")]
    pub prefix: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub datasheet: String,
    /// Each number once.
    pub pins: Vec<DescribedPin>,
    /// Of the body, along x and y. Its middle is the origin.
    pub body: Size,
    /// Of the tallest part above the board.
    #[serde(default)]
    pub height: Option<Length>,
    /// At least one for each pin.
    pub pads: Vec<DescribedPad>,
}

fn usual_prefix() -> String {
    "U".to_owned()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DescribedPin {
    /// Such as `3` or `A12`.
    pub number: String,
    #[serde(default)]
    pub name: String,
    pub kind: PinKind,
    /// Where it stands on the symbol. When left out: inputs left, outputs right, supply on top and ground below, all
    /// others where there is room.
    #[serde(default)]
    pub side: Option<PinSide>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PinSide {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DescribedPad {
    /// Of the pin that leads here. Several pads can have the same. Left out for pads and holes that only hold.
    #[serde(default)]
    pub number: String,
    pub at: Point,
    pub size: Size,
    #[serde(default)]
    pub form: PadForm,
    #[serde(default)]
    pub angle: Angle,
    /// Along x and y, for a pin that goes through the board. As large as `size`, it is a hole without copper.
    #[serde(default)]
    pub hole: Option<Size>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PadForm {
    /// A rectangle with slightly rounded corners.
    #[default]
    Rounded,
    Rectangle,
    /// With round ends. A circle when both sides are equal.
    Oval,
}

impl DescribedPad {
    /// Only a hole, for a screw or a peg.
    pub fn is_bare_hole(&self) -> bool {
        self.hole == Some(self.size)
    }
}
