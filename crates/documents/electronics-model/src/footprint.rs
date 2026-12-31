use allsmith_ids::FootprintId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Angle, Layer, LayerSet, Length, LibraryRef, Pad, Patch, Point, Presence, Ratio, Shape, Side, TextPlace};

/// Stands for the component's reference or value in a text.
pub const REFERENCE: &str = "${REFERENCE}";
pub const VALUE: &str = "${VALUE}";

/// The project's own copy of a footprint (A147), as seen from the front. On the back it is flipped as a whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Footprint {
    pub id: FootprintId,
    pub name: String,
    /// Where it was copied from.
    #[serde(default)]
    pub source: Option<LibraryRef>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub mount: Mount,
    /// What a new component starts with.
    #[serde(default)]
    pub presence: Presence,
    /// Of the tallest part above the board, for a component without a 3D shape (D47).
    #[serde(default)]
    pub height: Option<Length>,
    #[serde(default)]
    pub models: Vec<ComponentModel>,
    pub reference_text: LayerText,
    pub value_text: LayerText,
    #[serde(default)]
    pub pads: Vec<Pad>,
    #[serde(default)]
    pub drawings: Vec<LayerDrawing>,
    #[serde(default)]
    pub texts: Vec<LayerText>,
    #[serde(default)]
    pub keepouts: Vec<Keepout>,
    /// Numbers of pads whose nets this footprint joins on purpose, group by group (A176).
    #[serde(default)]
    pub net_ties: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Mount {
    Surface,
    ThroughHole,
    #[default]
    Other,
}

impl Footprint {
    /// KiCad's shape of a similar part that stands in for the one of this footprint. None once somebody has chosen a
    /// file.
    pub fn similar_shape(&self) -> Option<&ComponentModel> {
        let has_file = self.models.iter().any(ComponentModel::is_from_file);
        let is_similar = |shape: &&ComponentModel| matches!(shape.origin, Some(ShapeOrigin::Similar { .. }));
        self.models.iter().find(is_similar).filter(|_| !has_file)
    }
}

/// A 3D shape and how it stands on the footprint. The rotations are about x, y and z, in KiCad's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ComponentModel {
    /// Folder and file within KiCad's folder of 3D shapes, or what the file was called elsewhere.
    pub file: String,
    /// The project's own copy among its imported files (A138). Without one the shape is taken from KiCad's folder.
    #[serde(default)]
    pub copy: Option<String>,
    /// None for the shape that KiCad has for this footprint. It stays out of the file, so that projects from before it
    /// do not change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<ShapeOrigin>,
    #[serde(default)]
    pub offset: [Length; 3],
    #[serde(default)]
    pub rotation: [Angle; 3],
    #[serde(default = "full_size")]
    pub scale: [Ratio; 3],
}

impl ComponentModel {
    /// The one that KiCad has under this name, neither moved nor turned.
    pub fn new(file: impl Into<String>) -> Self {
        let ShapePlace { offset, rotation, scale } = ShapePlace::default();
        Self { file: file.into(), copy: None, origin: None, offset, rotation, scale }
    }

    /// Whether somebody has brought it along, so that nobody finds it in KiCad's folder.
    pub fn is_from_file(&self) -> bool {
        matches!(self.origin, Some(ShapeOrigin::File { .. }))
    }

    pub fn place(&self) -> ShapePlace {
        ShapePlace { offset: self.offset, rotation: self.rotation, scale: self.scale }
    }

    pub fn placed(self, place: &ShapePlace) -> Self {
        let ShapePlace { offset, rotation, scale } = *place;
        Self { offset, rotation, scale, ..self }
    }
}

/// Where a 3D shape comes from that is not the one KiCad has for this footprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum ShapeOrigin {
    /// KiCad's shape of a footprint that is alike.
    Similar {
        /// The one that this footprint names itself, in KiCad's folder of 3D shapes. Empty when it names none.
        instead_of: String,
    },
    /// Somebody has chosen a file.
    File {
        /// Where they have it from, such as the address of a page. Empty when nobody has said it.
        #[serde(default)]
        source: String,
        /// What its licence allows, in their words.
        #[serde(default)]
        license: String,
    },
}

/// Of a footprint seen from the front: x points to the right, y up, and z towards the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// How a 3D shape stands on its footprint, counted as KiCad does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ShapePlace {
    #[serde(default)]
    pub offset: [Length; 3],
    /// About x, y and z.
    #[serde(default)]
    pub rotation: [Angle; 3],
    #[serde(default = "full_size")]
    pub scale: [Ratio; 3],
}

impl Default for ShapePlace {
    fn default() -> Self {
        Self { offset: [Length::ZERO; 3], rotation: [Angle::ZERO; 3], scale: full_size() }
    }
}

fn full_size() -> [Ratio; 3] {
    [Ratio::ONE; 3]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LayerDrawing {
    pub layer: Layer,
    pub shape: Shape,
    /// Width of the pen.
    pub width: Length,
    #[serde(default)]
    pub filled: bool,
}

impl LayerDrawing {
    pub fn patches(&self) -> Vec<Patch> {
        self.shape.patches(self.width, self.filled)
    }
}

/// `${REFERENCE}` and `${VALUE}` in the text stand for those of the component. A text on a layer of the back is written
/// so that it reads right from there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LayerText {
    pub layer: Layer,
    pub text: String,
    pub place: TextPlace,
}

impl LayerText {
    /// What it says on a component with this reference and value.
    pub fn words(&self, reference: &str, value: &str) -> String {
        self.text.replace(REFERENCE, reference).replace(VALUE, value)
    }

    pub fn patches(&self, reference: &str, value: &str) -> Vec<Patch> {
        if self.place.hidden {
            return Vec::new();
        }
        let text = self.words(reference, value);
        match self.layer.side() {
            Some(Side::Back) => self.place.patches_from_behind(&text),
            Some(Side::Front) | None => self.place.patches(&text),
        }
    }
}

/// Where something must not lie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Keepout {
    pub layers: LayerSet,
    pub outline: Vec<Point>,
    pub forbids: Forbidden,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Forbidden {
    #[serde(default)]
    pub tracks: bool,
    #[serde(default)]
    pub vias: bool,
    #[serde(default)]
    pub pads: bool,
    #[serde(default)]
    pub areas: bool,
    #[serde(default)]
    pub components: bool,
}
