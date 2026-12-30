//! What a DXF file holds: its unit, its layers, its blocks, and what is drawn.

use std::collections::HashMap;

use super::{
    NotRead, Unit,
    shape::{Entity, Shape},
    tags::{Tag, Tags},
};
use crate::curve::Point;

/// Files with more are plans of buildings and maps, and their list would fill the memory.
const MOST_ENTITIES: usize = 200_000;
/// Enough for the longest polyline that `Drawn` takes.
const MOST_TAGS: usize = 400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Yes,
    /// The layer is switched off, but not what a block on it has on other layers.
    Off,
    Frozen,
}

#[derive(Default)]
pub struct Document<'a> {
    pub unit: Option<Unit>,
    pub entities: Vec<Item<'a>>,
    /// Those that are not shown. Names of layers and blocks are in capitals, because case does not matter in them.
    layers: HashMap<Vec<u8>, Shown>,
    blocks: HashMap<Vec<u8>, Block<'a>>,
}

pub struct Block<'a> {
    pub base: Point,
    pub items: Vec<Item<'a>>,
}

pub struct Item<'a> {
    pub layer: &'a [u8],
    /// A mistake in a block that is not used does no harm.
    pub shape: Result<Shape<'a>, NotRead>,
}

impl<'a> Document<'a> {
    pub fn read(bytes: &'a [u8]) -> Result<Self, NotRead> {
        let mut reader = Reader { tags: Tags::of(bytes), document: Self::default(), entities: 0 };
        reader.file()?;
        Ok(reader.document)
    }

    pub fn shown(&self, layer: &[u8]) -> Shown {
        if self.layers.is_empty() {
            return Shown::Yes;
        }
        self.layers.get(&layer.to_ascii_uppercase()).copied().unwrap_or(Shown::Yes)
    }

    /// By its name in capitals.
    pub fn block(&self, name: &[u8]) -> Option<&Block<'a>> {
        self.blocks.get(name)
    }
}

struct Reader<'a> {
    tags: Tags<'a>,
    document: Document<'a>,
    entities: usize,
}

impl<'a> Reader<'a> {
    fn file(&mut self) -> Result<(), NotRead> {
        const COMMENT: i32 = 999;
        loop {
            let tag = self.tags.next()?;
            if tag.is(0, "EOF") {
                return Ok(());
            }
            if tag.code == COMMENT {
                continue;
            }
            if !tag.is(0, "SECTION") {
                return Err(NotRead::not_dxf(format!("a section should begin at line {}", tag.line)));
            }
            match self.tags.next()?.value.to_ascii_uppercase().as_slice() {
                b"HEADER" => self.header()?,
                b"TABLES" => self.tables()?,
                b"BLOCKS" => self.blocks()?,
                b"ENTITIES" => {
                    let (_, items) = self.items("ENDSEC")?;
                    self.document.entities.extend(items);
                }
                _ => while !self.tags.next()?.is(0, "ENDSEC") {},
            }
        }
    }

    fn header(&mut self) -> Result<(), NotRead> {
        let mut variable: &[u8] = b"";
        loop {
            let tag = self.tags.next()?;
            match tag.code {
                0 => return Ok(()),
                9 => variable = tag.value,
                70 if variable == b"$INSUNITS" => self.document.unit = Unit::of_code(tag.integer()),
                _ => {}
            }
        }
    }

    fn tables(&mut self) -> Result<(), NotRead> {
        const FROZEN: i64 = 1;
        let mut tag = self.tags.next()?;
        while !tag.is(0, "ENDSEC") {
            let is_layer = tag.is(0, "LAYER");
            let (tags, next) = self.until_next(is_layer)?;
            tag = next;
            let layer = Entity { kind: b"LAYER", tags };
            let shown = match (layer.integer(70) & FROZEN, layer.integer(62)) {
                (FROZEN, _) => Shown::Frozen,
                (_, ..0) => Shown::Off,
                _ => continue,
            };
            if let Some(name) = layer.text(2) {
                self.document.layers.insert(name.to_ascii_uppercase(), shown);
            }
        }
        Ok(())
    }

    fn blocks(&mut self) -> Result<(), NotRead> {
        /// The content is in another file, or only laid over another file.
        const ELSEWHERE: i64 = 4 | 8;
        let mut tag = self.tags.next()?;
        while !tag.is(0, "ENDSEC") {
            if tag.is(0, "BLOCK") {
                let (head, items) = self.items("ENDBLK")?;
                let head = Entity { kind: b"BLOCK", tags: head };
                if head.integer(70) & ELSEWHERE == 0 {
                    let name = head.text(2).unwrap_or_default().to_ascii_uppercase();
                    self.document.blocks.insert(name, Block { base: head.point(10)?, items });
                }
            }
            tag = self.until_next(false)?.1;
        }
        Ok(())
    }

    /// The tags before the first entity, and all entities up to the `end`.
    fn items(&mut self, end: &str) -> Result<(Vec<Tag<'a>>, Vec<Item<'a>>), NotRead> {
        let (head, mut next) = self.until_next(true)?;
        let mut items = Vec::new();
        while !next.is(0, end) {
            if next.is(0, "ENDSEC") || next.is(0, "EOF") {
                return Err(NotRead::not_dxf(format!("a section or a block ends too early at line {}", next.line)));
            }
            self.entities += 1;
            if self.entities > MOST_ENTITIES {
                return Err(NotRead::not_dxf(format!("it has more than {MOST_ENTITIES} objects")));
            }
            let kind = next.value;
            let (tags, after) = self.until_next(Shape::is_read(kind))?;
            next = after;
            let entity = Entity { kind, tags };
            let mut corners = Vec::new();
            while entity.is("POLYLINE") && next.is(0, "VERTEX") {
                let (tags, after) = self.until_next(true)?;
                corners.push(Entity { kind: next.value, tags });
                next = after;
            }
            // It follows the corners of a polyline and the texts of a block.
            if next.is(0, "SEQEND") {
                next = self.until_next(false)?.1;
            }
            items.push(Item { layer: entity.text(8).unwrap_or(b"0"), shape: Shape::of(&entity, &corners) });
        }
        Ok((head, items))
    }

    /// The tags up to the next one with code 0, and that one. Without `all` only those that every entity can have.
    fn until_next(&mut self, all: bool) -> Result<(Vec<Tag<'a>>, Tag<'a>), NotRead> {
        let mut tags = Vec::new();
        loop {
            let tag = self.tags.next()?;
            if tag.code == 0 {
                return Ok((tags, tag));
            }
            if all || Entity::COMMON.contains(&tag.code) {
                tags.push(tag);
            }
            if tags.len() > MOST_TAGS {
                return Err(NotRead::not_dxf(format!("the object that ends at line {} is too long", tag.line)));
            }
        }
    }
}
