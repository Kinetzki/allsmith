//! Uses every tool on many random sketches. It may refuse, but must not panic or leave a sketch that is broken.

use std::collections::BTreeSet;

use allsmith_doc_model::{ConstraintRule as Rule, EntityId, Point2, Sketch, SketchGeometry};
use allsmith_sketch_outline::check;
use allsmith_sketch_tools::{SketchPlace, SketchTool, draw};

use crate::{
    common::*,
    edits::{applied, are_equal},
};

/// A small repeatable generator, so that a failure can be reproduced from its seed.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % limit as u64) as usize
    }

    fn pick(&mut self, items: &[EntityId]) -> EntityId {
        items[self.below(items.len())]
    }

    fn two(&mut self, items: &[EntityId]) -> [EntityId; 2] {
        let first = self.below(items.len());
        [first, first + 1 + self.below(items.len() - 1)].map(|index| items[index % items.len()])
    }

    /// On a coarse grid, so that much of it touches, overlaps or lies in one line.
    fn place(&mut self) -> Point2 {
        [self.below(9) as f64, self.below(9) as f64]
    }
}

fn sketch(r: &mut Random) -> Drawing {
    let mut drawing = Drawing::new();
    let points: Vec<_> = (0..8).map(|_| drawing.point(r.place())).collect();
    let mut curves = Vec::new();
    for _ in 0..6 {
        let ends = r.two(&points);
        let line = drawing.line(ends[0], ends[1]);
        if at(&drawing.0, ends[0]) == at(&drawing.0, ends[1]) {
            drawing.construction(line);
        }
        curves.push(line);
    }
    for _ in 0..2 {
        curves.push(drawing.circle(r.place(), 1.0 + r.below(4) as f64));
        let [x, y] = r.place();
        let radius = 1.0 + r.below(3) as f64;
        let [center, start, end] = [[x, y], [x + radius, y], [x, y - radius]].map(|at| drawing.point(at));
        curves.push(drawing.arc(center, start, end));
    }
    for _ in 0..5 {
        let ([point, other], curve) = (r.two(&points), r.pick(&curves));
        drawing.rule(match r.below(4) {
            0 => Rule::PointOn { point, curve },
            1 => Rule::Coincident { a: point, b: other },
            2 => Rule::Equal { a: curves[0], b: curves[1] },
            _ => Rule::Distance { a: point, b: other, value: 3.0 },
        });
    }
    if r.below(3) == 0 {
        drawing.construction(r.pick(&curves));
    }
    drawing
}

fn tool(r: &mut Random, sketch: &Sketch) -> SketchTool {
    let all: Vec<EntityId> = sketch.entities.iter().map(|entity| entity.id).collect();
    let is_curve = |entity: &EntityId| !matches!(geometry(sketch, *entity), Some(SketchGeometry::Point { .. }));
    let (curves, points): (Vec<EntityId>, Vec<EntityId>) = all.iter().copied().partition(is_curve);
    let size = [0.25, 1.0, 2.0, 5.0][r.below(4)];
    let place = |r: &mut Random| match r.below(2) {
        0 => SketchPlace::At(r.place()),
        _ => SketchPlace::Point(r.pick(&points)),
    };
    match r.below(8) {
        0 => SketchTool::RoundCorner { point: r.pick(&points), radius: size },
        1 => SketchTool::BevelCorner { point: r.pick(&points), size },
        2 | 3 => SketchTool::Trim { curve: r.pick(&curves), at: r.place() },
        4 => {
            let chosen = (0..=r.below(3)).map(|_| r.pick(&curves)).collect();
            let distance = if r.below(2) == 0 { size } else { -size };
            SketchTool::Offset { curves: chosen, distance, closed: r.below(2) == 0 }
        }
        5 => {
            let (from, to) = (place(r), place(r));
            SketchTool::Slot { from, to, width: size, construction: r.below(3) == 0 }
        }
        6 => {
            let (center, sides) = (place(r), 3 + r.below(5) as u32);
            let angle = [0.0, 30.0, 90.0][r.below(3)];
            SketchTool::Polygon { center, sides, across: size, angle, construction: r.below(3) == 0 }
        }
        _ => {
            let entities = (0..=r.below(4)).map(|_| r.pick(&all)).collect();
            SketchTool::Mirror { entities, line: r.pick(&curves) }
        }
    }
}

#[test]
fn t_sktool_06_random_sketches_never_break() {
    let mut used = [0; 7];
    for seed in 0..4_000 {
        let mut r = Random(seed);
        let mut sketch = sketch(&mut r).0;
        // One tool after the other works on what the last one left.
        for _ in 0..4 {
            let tool = tool(&mut r, &sketch);
            let Ok(drawn) = draw(&sketch, &tool) else { continue };
            used[match tool {
                SketchTool::RoundCorner { .. } => 0,
                SketchTool::BevelCorner { .. } => 1,
                SketchTool::Trim { .. } => 2,
                SketchTool::Offset { .. } => 3,
                SketchTool::Mirror { .. } => 4,
                SketchTool::Slot { .. } => 5,
                SketchTool::Polygon { .. } => 6,
            }] += 1;
            assert_eq!(check(&drawn.sketch), Ok(()), "seed {seed}: {tool:?}");
            let known: BTreeSet<EntityId> = drawn.sketch.entities.iter().map(|entity| entity.id).collect();
            assert_eq!(known.len(), drawn.sketch.entities.len(), "seed {seed}: {tool:?}");
            let named = drawn.sketch.constraints.iter().flat_map(|constraint| constraint.rule.entities());
            let missing: Vec<_> = named.filter(|entity| !known.contains(entity)).collect();
            assert!(missing.is_empty(), "seed {seed}: {tool:?} leaves rules without {missing:?}");
            // Each of them takes longer than the tool itself.
            if seed % 8 == 0 {
                let edited = applied(&sketch, drawn.edits(&sketch));
                assert!(are_equal(&edited, &drawn.sketch), "seed {seed}: {tool:?}");
            }
            sketch = drawn.sketch;
        }
    }
    assert!(used.iter().all(|times| *times > 100), "{used:?}");
}

#[test]
#[ignore = "slow"]
fn t_sktool_06_the_solver_agrees_on_random_sketches() {
    let mut solved = 0;
    for seed in 0..600 {
        let mut r = Random(seed);
        let Ok(sketch) = settle(&sketch(&mut r).0) else { continue };
        let tool = tool(&mut r, &sketch);
        let (Ok(()), Ok(drawn)) = (check(&sketch), draw(&sketch, &tool)) else { continue };
        let settled = settle(&drawn.sketch).unwrap_or_else(|error| panic!("seed {seed}: {tool:?}: {error:?}"));
        for entity in &settled.entities {
            if let SketchGeometry::Point { at: place } = entity.geometry {
                assert!(gap(place, at(&drawn.sketch, entity.id)) < 1e-5, "seed {seed}: {tool:?} moves {entity:?}");
            }
        }
        solved += 1;
    }
    assert!(solved > 50, "{solved}");
}
