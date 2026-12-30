//! What one entity of a DXF file draws, still in the units and the plane it is written in.

use super::{Kind, NotRead, placed::Placed, round::Round, spline::Spline, tags::Tag};
use crate::curve::{Piece, Point};

/// An entity with its tags, in the order of the file.
pub struct Entity<'a> {
    pub kind: &'a [u8],
    pub tags: Vec<Tag<'a>>,
}

impl<'a> Entity<'a> {
    const LAYER: i32 = 8;
    const HIDDEN: i32 = 60;
    const ON_PAPER: i32 = 67;
    /// What is read of entities that a sketch does not take.
    pub const COMMON: [i32; 3] = [Self::LAYER, Self::HIDDEN, Self::ON_PAPER];

    pub fn is(&self, kind: &str) -> bool {
        self.kind.eq_ignore_ascii_case(kind.as_bytes())
    }

    fn first(&self, code: i32) -> Option<&Tag<'a>> {
        self.tags.iter().find(|tag| tag.code == code)
    }

    pub fn text(&self, code: i32) -> Option<&'a [u8]> {
        self.first(code).map(|tag| tag.value)
    }

    pub fn integer(&self, code: i32) -> i64 {
        self.first(code).map_or(0, Tag::integer)
    }

    fn number(&self, code: i32, otherwise: f64) -> Result<f64, NotRead> {
        self.first(code).map_or(Ok(otherwise), Tag::number)
    }

    pub fn numbers(&self, code: i32) -> Result<Vec<f64>, NotRead> {
        self.tags.iter().filter(|tag| tag.code == code).map(Tag::number).collect()
    }

    /// X and Y. What stands above or below the plane is seen from above.
    pub fn point(&self, code: i32) -> Result<Point, NotRead> {
        Ok([self.number(code, 0.0)?, self.number(code + 10, 0.0)?])
    }

    pub fn points(&self, code: i32) -> Result<Vec<Point>, NotRead> {
        let across = self.numbers(code)?;
        let up = self.numbers(code + 10)?;
        if across.len() != up.len() {
            let line = self.first(code).map_or(0, |tag| tag.line);
            return Err(NotRead::not_dxf(format!("line {line}: a point needs X and Y")));
        }
        Ok(across.into_iter().zip(up).map(|(x, y)| [x, y]).collect())
    }

    /// The side from which the entity is drawn: from above, or from below, which swaps left and right. None if its plane
    /// is tilted.
    fn side(&self) -> Result<Option<Placed>, NotRead> {
        /// Some programs write a direction that is off by a rounding error.
        const UPRIGHT: f64 = 1e-3;
        let [x, y] = self.point(210)?;
        let z = self.number(230, 1.0)?;
        if x.abs().max(y.abs()) > UPRIGHT * z.abs() || z == 0.0 {
            return Ok(None);
        }
        Ok(Some(if z > 0.0 { Placed::AS_IT_IS } else { Placed::FROM_BELOW }))
    }
}

pub enum Shape<'a> {
    Line([Point; 2]),
    Round(Round),
    Pieces(Vec<Piece>),
    Spline(Spline),
    Block(Insert<'a>),
    LeftOut(Kind),
}

/// Copies of a block in columns and rows.
pub struct Insert<'a> {
    pub name: &'a [u8],
    /// For the first copy. The base of the block is not in it yet.
    pub placed: Placed,
    pub columns: i64,
    pub rows: i64,
    /// From one column to the next, and from one row to the next.
    pub steps: [Point; 2],
}

impl<'a> Shape<'a> {
    pub fn is_read(kind: &[u8]) -> bool {
        const KINDS: [&[u8]; 9] =
            [b"LINE", b"CIRCLE", b"ARC", b"ELLIPSE", b"LWPOLYLINE", b"POLYLINE", b"SPLINE", b"INSERT", b"ATTDEF"];
        KINDS.iter().any(|read| kind.eq_ignore_ascii_case(read))
    }

    /// `corners` are those of a polyline of the old kind.
    pub fn of(entity: &Entity<'a>, corners: &[Entity<'a>]) -> Result<Self, NotRead> {
        if entity.integer(Entity::ON_PAPER) == 1 {
            return Ok(Self::LeftOut(Kind::PrintLayout));
        }
        if entity.integer(Entity::HIDDEN) == 1 {
            return Ok(Self::LeftOut(Kind::Hidden));
        }
        match entity.kind.to_ascii_uppercase().as_slice() {
            b"LINE" => Ok(Self::Line([entity.point(10)?, entity.point(11)?])),
            b"CIRCLE" => Self::round(entity, 0.0, 360.0),
            b"ARC" => Self::round(entity, entity.number(50, 0.0)?, entity.number(51, 360.0)?),
            b"ELLIPSE" => Self::ellipse(entity),
            b"LWPOLYLINE" => Self::polyline(entity),
            b"POLYLINE" => Self::old_polyline(entity, corners),
            b"SPLINE" => Ok(Spline::of(entity)?.map_or(Self::LeftOut(Kind::Spline), Self::Spline)),
            b"INSERT" => Self::block(entity),
            // The place of a text in a block. The text itself comes with each copy.
            b"ATTDEF" => Ok(Self::Pieces(Vec::new())),
            other => Ok(Self::LeftOut(Kind::of(other))),
        }
    }

    fn round(entity: &Entity, from: f64, to: f64) -> Result<Self, NotRead> {
        let Some(side) = entity.side()? else { return Ok(Self::LeftOut(Kind::Tilted)) };
        let radius = entity.number(40, 0.0)?.abs();
        let turn = (to - from).rem_euclid(360.0);
        let round = Round {
            center: entity.point(10)?,
            axes: [[radius, 0.0], [0.0, radius]],
            from: from.to_radians(),
            turn: if turn == 0.0 { 360.0 } else { turn }.to_radians(),
        };
        Ok(Self::Round(round.placed(&side)))
    }

    fn ellipse(entity: &Entity) -> Result<Self, NotRead> {
        // Its centre and long axis are not in a plane of its own. Only the direction in which it runs depends on the side.
        let Some(side) = entity.side()? else { return Ok(Self::LeftOut(Kind::Tilted)) };
        let [x, y] = entity.point(11)?;
        let ratio = entity.number(40, 1.0)? * side.handedness();
        let (from, to) = (entity.number(41, 0.0)?, entity.number(42, std::f64::consts::TAU)?);
        let turn = (to - from).rem_euclid(std::f64::consts::TAU);
        Ok(Self::Round(Round {
            center: entity.point(10)?,
            axes: [[x, y], [-y * ratio, x * ratio]],
            from,
            turn: if turn < 1e-9 { std::f64::consts::TAU } else { turn },
        }))
    }

    fn polyline(entity: &Entity) -> Result<Self, NotRead> {
        let Some(side) = entity.side()? else { return Ok(Self::LeftOut(Kind::Tilted)) };
        let mut corners: Vec<(Point, f64)> = Vec::new();
        for tag in &entity.tags {
            match (tag.code, corners.last_mut()) {
                (10, _) => corners.push(([tag.number()?, 0.0], 0.0)),
                (20, Some((at, _))) => at[1] = tag.number()?,
                (42, Some((_, bulge))) => *bulge = tag.number()?,
                _ => {}
            }
        }
        Ok(Self::Pieces(pieces(&corners, entity.integer(70) & 1 != 0, &side)))
    }

    fn old_polyline(entity: &Entity, corners: &[Entity]) -> Result<Self, NotRead> {
        const CLOSED: i64 = 1;
        const IN_SPACE: i64 = 8;
        const MESH: i64 = 16 | 64;
        const FRAME_OF_CURVE: i64 = 16;
        let flags = entity.integer(70);
        if flags & MESH != 0 {
            return Ok(Self::LeftOut(Kind::Solid));
        }
        let side = if flags & IN_SPACE != 0 { Some(Placed::AS_IT_IS) } else { entity.side()? };
        let Some(side) = side else { return Ok(Self::LeftOut(Kind::Tilted)) };
        let corners = corners.iter().filter(|corner| corner.integer(70) & FRAME_OF_CURVE == 0);
        let corners = corners.map(|corner| Ok((corner.point(10)?, corner.number(42, 0.0)?)));
        let corners = corners.collect::<Result<Vec<_>, NotRead>>()?;
        Ok(Self::Pieces(pieces(&corners, flags & CLOSED != 0, &side)))
    }

    fn block(entity: &Entity<'a>) -> Result<Self, NotRead> {
        let Some(side) = entity.side()? else { return Ok(Self::LeftOut(Kind::Tilted)) };
        let turn = Placed::turned(entity.number(50, 0.0)?.to_radians());
        let scale = [entity.number(41, 1.0)?, entity.number(42, 1.0)?];
        let step = |along| side.way(turn.way(along));
        Ok(Self::Block(Insert {
            name: entity.text(2).unwrap_or_default(),
            placed: side.after(&Placed::moved(entity.point(10)?).after(&turn.after(&Placed::scaled(scale)))),
            columns: entity.integer(70).max(1),
            rows: entity.integer(71).max(1),
            steps: [step([entity.number(44, 0.0)?, 0.0]), step([0.0, entity.number(45, 0.0)?])],
        }))
    }
}

fn pieces(corners: &[(Point, f64)], is_closed: bool, side: &Placed) -> Vec<Piece> {
    let next = corners.iter().skip(1).chain(is_closed.then(|| corners.first()).flatten());
    let handedness = side.handedness();
    let pieces = corners.iter().zip(next);
    pieces
        .map(|((start, bulge), (end, _))| Piece {
            start: side.point(*start),
            end: side.point(*end),
            bulge: bulge * handedness,
        })
        .collect()
}
