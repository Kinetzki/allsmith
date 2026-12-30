//! Walks through what is drawn, also inside of blocks and of blocks in them.

use std::collections::BTreeMap;

use super::{
    Kind, LeftOut, NotRead,
    document::{Document, Item, Shown},
    drawn::Drawn,
    placed::Placed,
    round::Round,
    shape::{Insert, Shape},
};
use crate::curve::Piece;

const MOST_NESTED: usize = 8;
/// A few blocks in each other can stand for more copies than anybody could count.
const MOST_STEPS: usize = 300_000;
/// In millimetres. Numbers beyond this are a mistake, and sums with them would not be exact.
const FARTHEST: f64 = 1e12;

pub struct Walk<'d> {
    document: &'d Document<'d>,
    drawn: Drawn,
    left_out: BTreeMap<Kind, usize>,
    /// The blocks that the walk is in.
    inside: Vec<Vec<u8>>,
    steps: usize,
}

impl<'d> Walk<'d> {
    pub fn through(document: &'d Document<'d>, placed: &Placed) -> Result<(Drawn, Vec<LeftOut>), NotRead> {
        let left_out = BTreeMap::new();
        let mut walk = Self { document, drawn: Drawn::default(), left_out, inside: Vec::new(), steps: 0 };
        walk.items(&document.entities, placed, b"0")?;
        let left_out = walk.left_out.into_iter().map(|(kind, count)| LeftOut { kind, count });
        Ok((walk.drawn, left_out.collect()))
    }

    fn step(&mut self) -> Result<(), NotRead> {
        self.steps += 1;
        if self.steps > MOST_STEPS {
            return Err(NotRead::not_dxf(format!("its blocks stand for more than {MOST_STEPS} copies")));
        }
        Ok(())
    }

    fn leave_out(&mut self, kind: Kind) {
        *self.left_out.entry(kind).or_default() += 1;
    }

    /// What is on layer 0 in a block is on the layer of the block.
    fn items(&mut self, items: &[Item], placed: &Placed, layer_of_block: &[u8]) -> Result<(), NotRead> {
        for item in items {
            self.step()?;
            let layer = if item.layer == b"0" { layer_of_block } else { item.layer };
            let shown = self.document.shown(layer);
            let shape = item.shape.as_ref().map_err(Clone::clone)?;
            // A block on a layer that is only switched off still shows what it has on other layers.
            let is_shown = shown == Shown::Yes || shown == Shown::Off && matches!(shape, Shape::Block(_));
            match shape {
                Shape::LeftOut(kind) => self.leave_out(*kind),
                _ if !is_shown => self.leave_out(Kind::Hidden),
                Shape::Line([start, end]) => {
                    self.drawn.piece(Piece::line(placed.point(*start), placed.point(*end)))?;
                }
                Shape::Round(round) => round.placed(placed).draw(&mut self.drawn)?,
                Shape::Pieces(pieces) => self.pieces(pieces, placed)?,
                Shape::Spline(spline) => spline.draw(placed, &mut self.drawn)?,
                Shape::Block(insert) => self.block(insert, placed, layer)?,
            }
        }
        Ok(())
    }

    fn pieces(&mut self, pieces: &[Piece], placed: &Placed) -> Result<(), NotRead> {
        let keeps_shape = placed.keeps_shape();
        for piece in pieces {
            if piece.bulge == 0.0 || keeps_shape {
                let (start, end) = (placed.point(piece.start), placed.point(piece.end));
                self.drawn.piece(Piece { start, end, bulge: piece.bulge * placed.handedness() })?;
            } else {
                Round::of_arc(piece).placed(placed).draw(&mut self.drawn)?;
            }
        }
        Ok(())
    }

    fn block(&mut self, insert: &Insert, placed: &Placed, layer: &[u8]) -> Result<(), NotRead> {
        let document = self.document;
        let name = insert.name.to_ascii_uppercase();
        let Some(block) = document.block(&name) else {
            self.leave_out(Kind::OtherFile);
            return Ok(());
        };
        if self.inside.contains(&name) {
            return Err(NotRead::not_dxf(format!(
                "the block {} contains itself",
                String::from_utf8_lossy(insert.name)
            )));
        }
        if self.inside.len() == MOST_NESTED {
            self.leave_out(Kind::TooDeep);
            return Ok(());
        }
        self.inside.push(name);
        let first = insert.placed.after(&Placed::moved(block.base.map(|number| -number)));
        let [column, row] = insert.steps;
        for up in 0..insert.rows {
            for across in 0..insert.columns {
                self.step()?;
                let aside = [0, 1].map(|axis| column[axis] * across as f64 + row[axis] * up as f64);
                let copy = placed.after(&Placed::moved(aside).after(&first));
                if copy.largest() > FARTHEST {
                    return Err(NotRead::not_dxf("a block is too large or too far away"));
                }
                self.items(&block.items, &copy, layer)?;
            }
        }
        self.inside.pop();
        Ok(())
    }
}
