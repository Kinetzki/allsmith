//! The layers of a board, under KiCad's names, which agents and engineers know.

use std::{fmt, str::FromStr};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::text_form::text_form;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Side {
    #[default]
    Front,
    Back,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Front => Self::Back,
            Self::Back => Self::Front,
        }
    }

    pub fn copper(self) -> CopperLayer {
        match self {
            Self::Front => CopperLayer::FRONT,
            Self::Back => CopperLayer::BACK,
        }
    }

    fn letter(self) -> char {
        match self {
            Self::Front => 'F',
            Self::Back => 'B',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0:?} is not a layer")]
pub struct NotALayer(String);

/// `F.Cu`, `In1.Cu` to `In30.Cu`, or `B.Cu`. The order is the one through the board, from the front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(export, type = "string")]
pub struct CopperLayer(u8);

impl CopperLayer {
    pub const FRONT: Self = Self(0);
    pub const BACK: Self = Self(31);
    pub const MAX_COUNT: u8 = 32;

    /// Counted from the front, from 1 to 30.
    pub const fn inner(number: u8) -> Option<Self> {
        if number >= 1 && number <= 30 { Some(Self(number)) } else { None }
    }

    /// All layers of a board that has `count` of them, from the front.
    pub fn stack(count: u8) -> impl DoubleEndedIterator<Item = Self> + Clone {
        (0..count).map(move |index| if index + 1 == count { Self::BACK } else { Self(index) })
    }

    pub fn is_on(self, count: u8) -> bool {
        self == Self::BACK || self.0 + 1 < count
    }

    /// Where the layer comes to lie when a board with `count` layers is turned over.
    pub fn flipped(self, count: u8) -> Self {
        match self {
            Self::FRONT => Self::BACK,
            Self::BACK => Self::FRONT,
            Self(inner) => Self(count.saturating_sub(1).saturating_sub(inner).max(1)),
        }
    }

    pub fn side(self) -> Option<Side> {
        match self {
            Self::FRONT => Some(Side::Front),
            Self::BACK => Some(Side::Back),
            _ => None,
        }
    }

    pub(crate) fn index(self) -> u8 {
        self.0
    }
}

impl fmt::Display for CopperLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::FRONT => f.write_str("F.Cu"),
            Self::BACK => f.write_str("B.Cu"),
            Self(inner) => write!(f, "In{inner}.Cu"),
        }
    }
}

impl FromStr for CopperLayer {
    type Err = NotALayer;
    fn from_str(text: &str) -> Result<Self, NotALayer> {
        let inner = || {
            let number = text.strip_prefix("In")?.strip_suffix(".Cu")?;
            // KiCad writes no leading zero or sign, and a second spelling would hide that two names are one layer.
            number.parse().ok().filter(|parsed: &u8| parsed.to_string() == number).and_then(Self::inner)
        };
        match text {
            "F.Cu" => Ok(Self::FRONT),
            "B.Cu" => Ok(Self::BACK),
            _ => inner().ok_or_else(|| NotALayer(text.to_owned())),
        }
    }
}

text_form!(CopperLayer, "CopperLayer", "`F.Cu`, `B.Cu`, or `In1.Cu` to `In30.Cu`");

/// Every layer something can lie on. `Print` is KiCad's silkscreen, `Body` its fabrication layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(export, type = "string")]
pub enum Layer {
    Copper(CopperLayer),
    Adhesive(Side),
    Paste(Side),
    Print(Side),
    Mask(Side),
    Courtyard(Side),
    Body(Side),
    Edge,
    Margin,
    Drawings,
    Comments,
    Eco(u8),
    User(u8),
}

type OnASide = fn(Side) -> Layer;

const SIDED: [(&str, OnASide); 6] = [
    ("Adhes", Layer::Adhesive),
    ("Paste", Layer::Paste),
    ("SilkS", Layer::Print),
    ("Mask", Layer::Mask),
    ("CrtYd", Layer::Courtyard),
    ("Fab", Layer::Body),
];
const SINGLE: [(&str, Layer); 6] = [
    ("Edge.Cuts", Layer::Edge),
    ("Margin", Layer::Margin),
    ("Dwgs.User", Layer::Drawings),
    ("Cmts.User", Layer::Comments),
    ("Eco1.User", Layer::Eco(1)),
    ("Eco2.User", Layer::Eco(2)),
];
const USER_LAYERS: u8 = 45;
const FIRST_SIDED: u8 = 32;
const FIRST_SINGLE: u8 = FIRST_SIDED + 2 * SIDED.len() as u8;
const FIRST_USER: u8 = FIRST_SINGLE + SINGLE.len() as u8;
const COUNT: u8 = FIRST_USER + USER_LAYERS;

impl Layer {
    pub fn flipped(self, copper_layers: u8) -> Self {
        match self {
            Self::Copper(layer) => Self::Copper(layer.flipped(copper_layers)),
            Self::Adhesive(side) => Self::Adhesive(side.other()),
            Self::Paste(side) => Self::Paste(side.other()),
            Self::Print(side) => Self::Print(side.other()),
            Self::Mask(side) => Self::Mask(side.other()),
            Self::Courtyard(side) => Self::Courtyard(side.other()),
            Self::Body(side) => Self::Body(side.other()),
            Self::Edge | Self::Margin | Self::Drawings | Self::Comments | Self::Eco(_) | Self::User(_) => self,
        }
    }

    pub fn copper(self) -> Option<CopperLayer> {
        match self {
            Self::Copper(layer) => Some(layer),
            _ => None,
        }
    }

    /// None for layers that are the same from both sides, and for inner copper.
    pub fn side(self) -> Option<Side> {
        match self {
            Self::Copper(layer) => layer.side(),
            Self::Adhesive(side)
            | Self::Paste(side)
            | Self::Print(side)
            | Self::Mask(side)
            | Self::Courtyard(side)
            | Self::Body(side) => Some(side),
            Self::Edge | Self::Margin | Self::Drawings | Self::Comments | Self::Eco(_) | Self::User(_) => None,
        }
    }

    fn index(self) -> u8 {
        let sided = |kind: u8, side: Side| FIRST_SIDED + 2 * kind + side as u8;
        match self {
            Self::Copper(layer) => layer.index(),
            Self::Adhesive(side) => sided(0, side),
            Self::Paste(side) => sided(1, side),
            Self::Print(side) => sided(2, side),
            Self::Mask(side) => sided(3, side),
            Self::Courtyard(side) => sided(4, side),
            Self::Body(side) => sided(5, side),
            Self::Edge => FIRST_SINGLE,
            Self::Margin => FIRST_SINGLE + 1,
            Self::Drawings => FIRST_SINGLE + 2,
            Self::Comments => FIRST_SINGLE + 3,
            Self::Eco(number) => FIRST_SINGLE + 3 + number.clamp(1, 2),
            Self::User(number) => FIRST_USER + number.clamp(1, USER_LAYERS) - 1,
        }
    }

    fn at(index: u8) -> Self {
        if index < FIRST_SIDED {
            return Self::Copper(CopperLayer(index));
        }
        if index < FIRST_SINGLE {
            let offset = index - FIRST_SIDED;
            let side = if offset.is_multiple_of(2) { Side::Front } else { Side::Back };
            return SIDED[usize::from(offset / 2)].1(side);
        }
        match SINGLE.get(usize::from(index - FIRST_SINGLE)) {
            Some((_, layer)) => *layer,
            None => Self::User(index - FIRST_USER + 1),
        }
    }
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, side) = match self {
            Self::Copper(layer) => return layer.fmt(f),
            Self::User(number) => return write!(f, "User.{number}"),
            Self::Edge | Self::Margin | Self::Drawings | Self::Comments | Self::Eco(_) => {
                return f.write_str(SINGLE[usize::from(self.index() - FIRST_SINGLE)].0);
            }
            Self::Adhesive(side) => ("Adhes", side),
            Self::Paste(side) => ("Paste", side),
            Self::Print(side) => ("SilkS", side),
            Self::Mask(side) => ("Mask", side),
            Self::Courtyard(side) => ("CrtYd", side),
            Self::Body(side) => ("Fab", side),
        };
        write!(f, "{}.{name}", side.letter())
    }
}

impl FromStr for Layer {
    type Err = NotALayer;
    fn from_str(text: &str) -> Result<Self, NotALayer> {
        if let Ok(layer) = text.parse() {
            return Ok(Self::Copper(layer));
        }
        if let Some((_, layer)) = SINGLE.iter().find(|(name, _)| *name == text) {
            return Ok(*layer);
        }
        let sided = |letter: &str, side: Side| {
            let name = text.strip_prefix(letter)?;
            SIDED.iter().find(|(kind, _)| *kind == name).map(|(_, layer)| layer(side))
        };
        let user = || {
            let number = text.strip_prefix("User.")?;
            let parsed: u8 = number.parse().ok()?;
            ((1..=USER_LAYERS).contains(&parsed) && parsed.to_string() == number).then_some(Self::User(parsed))
        };
        sided("F.", Side::Front)
            .or_else(|| sided("B.", Side::Back))
            .or_else(user)
            .ok_or_else(|| NotALayer(text.to_owned()))
    }
}

text_form!(Layer, "Layer", "KiCad's name of a layer, such as `F.Cu`, `F.SilkS`, `B.Mask` or `Edge.Cuts`");

/// Layers as KiCad lists them at a pad: `*.Cu` stands for all copper layers, `*.Mask` for both sides.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "Vec<String>", into = "Vec<String>")]
#[ts(export, type = "Array<string>")]
pub struct LayerSet(u128);

impl LayerSet {
    pub const ALL: Self = Self((1 << COUNT) - 1);
    pub const ALL_COPPER: Self = Self(u32::MAX as u128);

    pub fn contains(self, layer: Layer) -> bool {
        self.0 & (1 << layer.index()) != 0
    }

    pub fn insert(&mut self, layer: Layer) {
        self.0 |= 1 << layer.index();
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub fn iter(self) -> impl Iterator<Item = Layer> {
        (0..COUNT).filter(move |index| self.0 & (1 << index) != 0).map(Layer::at)
    }

    /// The copper layers among them that a board with `count` layers has.
    pub fn copper(self, count: u8) -> impl Iterator<Item = CopperLayer> {
        CopperLayer::stack(count).filter(move |layer| self.contains(Layer::Copper(*layer)))
    }

    /// `*.Cu` stays all copper, whatever the number of layers.
    pub fn flipped(self, copper_layers: u8) -> Self {
        let copper = if self.0 & Self::ALL_COPPER.0 == Self::ALL_COPPER.0 { Self::ALL_COPPER } else { Self::default() };
        self.iter()
            .filter(|layer| copper.is_empty() || layer.copper().is_none())
            .map(|layer| layer.flipped(copper_layers))
            .fold(copper, |mut set, layer| {
                set.insert(layer);
                set
            })
    }

    /// The shortest list of names, in a fixed order.
    pub fn names(self) -> Vec<String> {
        let mut names = Vec::new();
        let mut rest = self;
        if self.0 & Self::ALL_COPPER.0 == Self::ALL_COPPER.0 {
            names.push("*.Cu".to_owned());
            rest.0 &= !Self::ALL_COPPER.0;
        }
        for (kind, layer) in SIDED {
            let both = Self::from_iter([layer(Side::Front), layer(Side::Back)]);
            if rest.0 & both.0 == both.0 {
                names.push(format!("*.{kind}"));
                rest.0 &= !both.0;
            }
        }
        names.extend(rest.iter().map(|layer| layer.to_string()));
        names
    }

    /// Also understands KiCad's `F&B.Cu`.
    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, NotALayer> {
        names.into_iter().try_fold(Self::default(), |set, name| Ok(set.and(Self::named(name)?)))
    }

    fn named(name: &str) -> Result<Self, NotALayer> {
        let both = |kind: &str| {
            let layer = SIDED.iter().find(|(name, _)| *name == kind)?.1;
            Some(Self::from_iter([layer(Side::Front), layer(Side::Back)]))
        };
        match name {
            "*.Cu" => Ok(Self::ALL_COPPER),
            "F&B.Cu" => Ok(Self::from_iter([Side::Front, Side::Back].map(|side| Layer::Copper(side.copper())))),
            _ => match name.strip_prefix("*.") {
                Some(kind) => both(kind).ok_or_else(|| NotALayer(name.to_owned())),
                None => name.parse().map(|layer: Layer| Self::from_iter([layer])),
            },
        }
    }
}

impl FromIterator<Layer> for LayerSet {
    fn from_iter<I: IntoIterator<Item = Layer>>(layers: I) -> Self {
        layers.into_iter().fold(Self::default(), |mut set, layer| {
            set.insert(layer);
            set
        })
    }
}

impl TryFrom<Vec<String>> for LayerSet {
    type Error = NotALayer;
    fn try_from(names: Vec<String>) -> Result<Self, NotALayer> {
        Self::from_names(names.iter().map(String::as_str))
    }
}

impl From<LayerSet> for Vec<String> {
    fn from(layers: LayerSet) -> Self {
        layers.names()
    }
}

impl fmt::Debug for LayerSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.names().join(" "))
    }
}
