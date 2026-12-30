//! Files for laser cutters and routers: one flat shape at its true size, and nothing else (A767).

use thiserror::Error;

use crate::{
    Curve, Point, SAME_CORNER,
    curve::{Piece, corners, distance},
    dxf::{self, Frame, Handle, Layer, SOLID_LINE, Tags, TextStyle},
};

const LAYER: &str = "CUT";

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NotCut {
    #[error("there is nothing to cut")]
    Nothing,
    #[error("the outline is open at ({:.3}, {:.3})", at[0], at[1])]
    Open { at: Point },
}

#[derive(Debug, Clone, PartialEq)]
pub struct CutOut {
    pub file: Vec<u8>,
    /// The lowest and the highest corner of all outlines.
    pub corners: [Point; 2],
}

/// Writes closed outlines as DXF: one around the shape, and one for each hole.
///
/// The curves of an outline follow one another, but each of them may run in either direction.
pub fn cutting(outlines: &[Vec<Curve>]) -> Result<CutOut, NotCut> {
    let corners = corners(outlines.iter().flatten()).ok_or(NotCut::Nothing)?;
    let mut polylines = Vec::new();
    for outline in outlines {
        let pieces: Vec<Piece> = outline.iter().filter_map(Piece::of).collect();
        if !pieces.is_empty() {
            polylines.push(one_after_the_other(pieces)?);
        }
    }
    let frame = Frame {
        corners,
        line_types: &[],
        layers: &[Layer { name: LAYER, line_type: SOLID_LINE, width: None }],
        text_styles: &[TextStyle { name: "Standard", font_file: "arial.ttf" }],
    };
    let file = dxf::encode(&frame, |tags, space| {
        polylines.iter().for_each(|pieces| polyline(tags, space, pieces));
        for curve in outlines.iter().flatten() {
            if let Curve::Circle { center, radius } = curve {
                entity(tags, space, "CIRCLE", "AcDbCircle");
                tags.point(10, *center);
                tags.number(40, *radius);
            }
        }
    });
    Ok(CutOut { file, corners })
}

fn polyline(tags: &mut Tags, space: Handle, pieces: &[Piece]) {
    const CLOSED: u8 = 1;
    entity(tags, space, "LWPOLYLINE", "AcDbPolyline");
    tags.tag(90, pieces.len());
    tags.tag(70, CLOSED);
    for Piece { start: [x, y], bulge, .. } in pieces {
        tags.number(10, *x);
        tags.number(20, *y);
        if *bulge != 0.0 {
            tags.exact(42, *bulge);
        }
    }
}

fn entity(tags: &mut Tags, space: Handle, kind: &str, class: &str) {
    tags.object(kind, space, &["AcDbEntity"]);
    tags.tag(8, LAYER);
    tags.tag(100, class);
}

/// Turns the pieces so that each begins where the one before it ends, and the first where the last one ends.
fn one_after_the_other(mut pieces: Vec<Piece>) -> Result<Vec<Piece>, NotCut> {
    if let [first, second, ..] = &mut pieces[..] {
        let gap = |at: Point| distance(at, second.start).min(distance(at, second.end));
        if gap(first.start) < gap(first.end) {
            *first = first.reversed();
        }
    }
    let mut at = pieces[0].end;
    for next in &mut pieces[1..] {
        if distance(at, next.end) < distance(at, next.start) {
            *next = next.reversed();
        }
        if distance(at, next.start) > SAME_CORNER {
            return Err(NotCut::Open { at });
        }
        at = next.end;
    }
    if distance(at, pieces[0].start) > SAME_CORNER { Err(NotCut::Open { at }) } else { Ok(pieces) }
}
