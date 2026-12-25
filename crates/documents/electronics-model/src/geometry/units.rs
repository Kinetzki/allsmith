//! Whole nanometres and millionths of a degree inside, millimetres and degrees in files, tools and fields.

use std::{
    fmt,
    ops::{Add, AddAssign, Neg, Sub},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

const NM_PER_MM: f64 = 1e6;
/// Far beyond any limit, and small enough that no sum of coordinates overflows.
const MAX_MM: f64 = 1e9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("must be a number of ordinary size")]
pub struct NotAMeasure;

fn nanometres(mm: f64) -> Result<i64, NotAMeasure> {
    if mm.abs() <= MAX_MM { Ok((mm * NM_PER_MM).round() as i64) } else { Err(NotAMeasure) }
}

fn millimetres(nm: i64) -> f64 {
    nm as f64 / NM_PER_MM
}

/// In millimetres.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(export, type = "number")]
pub struct Length(i64);

impl Length {
    pub const ZERO: Self = Self(0);

    pub const fn from_nm(nm: i64) -> Self {
        Self(nm)
    }

    pub const fn from_um(um: i64) -> Self {
        Self(um * 1000)
    }

    pub const fn nm(self) -> i64 {
        self.0
    }

    pub fn mm(self) -> f64 {
        millimetres(self.0)
    }
}

impl TryFrom<f64> for Length {
    type Error = NotAMeasure;
    fn try_from(mm: f64) -> Result<Self, NotAMeasure> {
        nanometres(mm).map(Self)
    }
}

impl From<Length> for f64 {
    fn from(length: Length) -> f64 {
        length.mm()
    }
}

impl fmt::Debug for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} mm", self.mm())
    }
}

impl Add for Length {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Length {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

/// A plain factor, in whole millionths.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(export, type = "number")]
pub struct Ratio(i64);

impl Ratio {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1_000_000);

    pub fn of(self, length: Length) -> Length {
        Length((length.0 as f64 * f64::from(self)).round() as i64)
    }
}

impl TryFrom<f64> for Ratio {
    type Error = NotAMeasure;
    fn try_from(factor: f64) -> Result<Self, NotAMeasure> {
        nanometres(factor).map(Self)
    }
}

impl From<Ratio> for f64 {
    fn from(ratio: Ratio) -> f64 {
        millimetres(ratio.0)
    }
}

impl fmt::Debug for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f64::from(*self).fmt(f)
    }
}

/// `[x, y]` in millimetres. The fields hold nanometres.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "[f64; 2]", into = "[f64; 2]")]
#[ts(export, type = "[number, number]")]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

impl Point {
    pub const ORIGIN: Self = Self { x: 0, y: 0 };

    pub const fn nm(x: i64, y: i64) -> Self {
        Self { x, y }
    }

    pub const fn um(x: i64, y: i64) -> Self {
        Self { x: x * 1000, y: y * 1000 }
    }

    pub fn mm(self) -> [f64; 2] {
        [millimetres(self.x), millimetres(self.y)]
    }

    /// In nanometres.
    pub fn distance(self, other: Self) -> f64 {
        ((self.x - other.x) as f64).hypot((self.y - other.y) as f64)
    }
}

impl TryFrom<[f64; 2]> for Point {
    type Error = NotAMeasure;
    fn try_from([x, y]: [f64; 2]) -> Result<Self, NotAMeasure> {
        Ok(Self { x: nanometres(x)?, y: nanometres(y)? })
    }
}

impl From<Point> for [f64; 2] {
    fn from(point: Point) -> [f64; 2] {
        point.mm()
    }
}

impl fmt::Debug for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [x, y] = self.mm();
        write!(f, "({x}, {y})")
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y }
    }
}

impl AddAssign for Point {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Point {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self { x: self.x - other.x, y: self.y - other.y }
    }
}

impl Neg for Point {
    type Output = Self;
    fn neg(self) -> Self {
        Self { x: -self.x, y: -self.y }
    }
}

/// `[width, height]` in millimetres.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(from = "[Length; 2]", into = "[Length; 2]")]
#[ts(export, type = "[number, number]")]
pub struct Size {
    pub width: Length,
    pub height: Length,
}

impl Size {
    pub const fn new(width: Length, height: Length) -> Self {
        Self { width, height }
    }

    pub const fn square(side: Length) -> Self {
        Self { width: side, height: side }
    }

    pub fn smaller(self) -> Length {
        self.width.min(self.height)
    }
}

impl From<[Length; 2]> for Size {
    fn from([width, height]: [Length; 2]) -> Self {
        Self { width, height }
    }
}

impl From<Size> for [Length; 2] {
    fn from(size: Size) -> [Length; 2] {
        [size.width, size.height]
    }
}

impl fmt::Debug for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} x {} mm", self.width.mm(), self.height.mm())
    }
}

/// In degrees counterclockwise, from 0 to below 360.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(export, type = "number")]
pub struct Angle(i32);

impl Angle {
    const PARTS: i32 = 1_000_000;
    const FULL: i32 = 360 * Self::PARTS;
    const QUARTER: i32 = 90 * Self::PARTS;
    pub const ZERO: Self = Self(0);

    pub const fn from_degrees(degrees: i32) -> Self {
        Self(degrees.rem_euclid(360) * Self::PARTS)
    }

    pub fn degrees(self) -> f64 {
        f64::from(self.0) / f64::from(Self::PARTS)
    }

    /// Where the unit vector along x points after the turn. Exact for quarter turns.
    pub fn direction(self) -> [f64; 2] {
        match self.quarters() {
            Some(Turn::None) => [1.0, 0.0],
            Some(Turn::Quarter) => [0.0, 1.0],
            Some(Turn::Half) => [-1.0, 0.0],
            Some(Turn::ThreeQuarters) => [0.0, -1.0],
            None => {
                let (sin, cos) = self.degrees().to_radians().sin_cos();
                [cos, sin]
            }
        }
    }

    /// Whether a text at this angle would have to be read upside down. KiCad draws the line at the same place.
    pub fn is_on_its_head(self) -> bool {
        self.0 > Self::QUARTER && self.0 <= 3 * Self::QUARTER
    }

    pub fn quarters(self) -> Option<Turn> {
        match self.0 {
            0 => Some(Turn::None),
            Self::QUARTER => Some(Turn::Quarter),
            n if n == 2 * Self::QUARTER => Some(Turn::Half),
            n if n == 3 * Self::QUARTER => Some(Turn::ThreeQuarters),
            _ => None,
        }
    }
}

impl TryFrom<f64> for Angle {
    type Error = NotAMeasure;
    fn try_from(degrees: f64) -> Result<Self, NotAMeasure> {
        if degrees.abs() > MAX_MM || degrees.is_nan() {
            return Err(NotAMeasure);
        }
        let parts = (degrees.rem_euclid(360.0) * f64::from(Self::PARTS)).round() as i32;
        Ok(Self(parts % Self::FULL))
    }
}

impl From<Angle> for f64 {
    fn from(angle: Angle) -> f64 {
        angle.degrees()
    }
}

impl From<Turn> for Angle {
    fn from(turn: Turn) -> Self {
        Self(i32::from(turn as u8) * Self::QUARTER)
    }
}

impl Add for Angle {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self((self.0 + other.0) % Self::FULL)
    }
}

impl Neg for Angle {
    type Output = Self;
    fn neg(self) -> Self {
        Self((Self::FULL - self.0) % Self::FULL)
    }
}

impl Sub for Angle {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl fmt::Debug for Angle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}°", self.degrees())
    }
}

/// 0, 90, 180 or 270 degrees counterclockwise. Everything on a page is turned in these steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(try_from = "u16", into = "u16")]
#[ts(export, type = "0 | 90 | 180 | 270")]
#[repr(u8)]
pub enum Turn {
    #[default]
    None = 0,
    Quarter = 1,
    Half = 2,
    ThreeQuarters = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("must be 0, 90, 180 or 270")]
pub struct NotATurn;

impl TryFrom<u16> for Turn {
    type Error = NotATurn;
    fn try_from(degrees: u16) -> Result<Self, NotATurn> {
        match degrees {
            0 => Ok(Self::None),
            90 => Ok(Self::Quarter),
            180 => Ok(Self::Half),
            270 => Ok(Self::ThreeQuarters),
            _ => Err(NotATurn),
        }
    }
}

impl From<Turn> for u16 {
    fn from(turn: Turn) -> u16 {
        turn as u16 * 90
    }
}

impl Add for Turn {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        match (self as u8 + other as u8) % 4 {
            0 => Self::None,
            1 => Self::Quarter,
            2 => Self::Half,
            _ => Self::ThreeQuarters,
        }
    }
}
