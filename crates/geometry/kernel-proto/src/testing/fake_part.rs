//! What each feature does to a part made of boxes.

use std::{collections::BTreeMap, f64::consts::PI};

use allsmith_doc_model::{
    AxisRef, BodyId, BodyMotion, BodyOperation, BooleanOperation, ExtrudeDirection, ExtrudeEnd, Feature, FeatureId,
    FeatureKind, HoleDepth, KeptHalves, PlaneRef, ShapeRef,
    limits::{MAX_BODY_COPIES, MAX_PATTERN_COUNT},
};
use glam::{DAffine3, DMat3, DVec3};

use super::{
    fake_block::{Block, bounds},
    fake_sketch::{Footprint, frame},
};
use crate::{KernelError, SketchPlane};

#[derive(Debug, Clone, Default)]
pub(super) struct FakePart {
    pub blocks: Vec<Block>,
    footprints: BTreeMap<FeatureId, Footprint>,
}

impl FakePart {
    pub fn sketch_plane(&self, feature: FeatureId) -> Option<SketchPlane> {
        self.footprints.get(&feature).map(Footprint::plane)
    }

    pub fn add(&mut self, feature: &Feature, import: Option<&[u8]>) -> Result<(), KernelError> {
        let id = feature.id;
        match &feature.kind {
            FeatureKind::Sketch { sketch } => {
                let footprint = Footprint::new(sketch, self)?;
                self.footprints.insert(id, footprint);
            }
            FeatureKind::Extrude { sketch, distance, direction, until, other_side, operation } => {
                let is_symmetric = *direction == ExtrudeDirection::Symmetric;
                let way = if *direction == ExtrudeDirection::Reverse { -1.0 } else { 1.0 };
                let (from, to) = match until {
                    None if is_symmetric => (-distance / 2.0, distance / 2.0),
                    None => (-other_side.unwrap_or(0.0), *distance),
                    Some(ExtrudeEnd::ThroughAll) => {
                        let start = self.footprint(*sketch)?.origin;
                        let block = self.target(operation.target())?;
                        let through = start.distance(block.min.midpoint(block.max)) + block.size().length();
                        (if is_symmetric { -through } else { 0.0 }, through)
                    }
                    Some(ExtrudeEnd::Face { face, offset }) => (0.0, self.way_to(*sketch, face, way)? + offset),
                };
                let solid = self.swept(id, &[*sketch], way * from, way * to)?;
                self.combine(solid, *operation)?;
            }
            FeatureKind::Revolve { sketch, operation, .. } => {
                let reach = self.footprint(*sketch)?.larger_side();
                let solid = self.swept(id, &[*sketch], -reach, reach)?;
                self.combine(solid, *operation)?;
            }
            FeatureKind::Sweep { profile, path, operation } => {
                let length = self.footprint(*path)?.larger_side();
                let solid = self.swept(id, &[*profile], 0.0, length.max(1.0))?;
                self.combine(solid, *operation)?;
            }
            FeatureKind::Loft { profiles, operation, .. } => {
                let solid = self.swept(id, profiles, 0.0, 0.0)?;
                self.combine(solid, *operation)?;
            }
            FeatureKind::Fillet { edges, radius: size } | FeatureKind::Chamfer { edges, distance: size, .. } => {
                let role = feature.kind.label().to_lowercase();
                edges.iter().try_for_each(|edge| self.blend(id, &role, edge, *size))?;
            }
            FeatureKind::Shell { openings, thickness, outward } => self.hollow(openings, *thickness, *outward)?,
            FeatureKind::Hole { sketch, diameter, depth, target, .. } => {
                let holes = self.footprint(*sketch)?.free_points;
                if holes == 0 {
                    return rejected("the sketch has no free-standing points to drill at");
                }
                let block = self.target(*target)?;
                let depth = match depth {
                    HoleDepth::Blind { depth } => *depth,
                    HoleDepth::Through => block.size().max_element(),
                };
                block.volume -= holes as f64 * PI * diameter * diameter / 4.0 * depth;
            }
            FeatureKind::Text { plane, text, height, depth, x, y, reverse, operation, .. } => {
                let [origin, across, up] = frame(plane, self)?;
                let goes_in = matches!(operation, BodyOperation::Cut { .. } | BodyOperation::Intersect { .. });
                let way = across.cross(up) * if goes_in == *reverse { *depth } else { -depth };
                let start = origin + across * *x + up * *y;
                let end = start + across * *height * text.chars().count() as f64 + up * *height + way;
                let (min, max) = bounds([start, end].into_iter());
                self.combine(block(id, min, max, way), *operation)?;
            }
            FeatureKind::Thread { face, .. } => {
                let lost = || KernelError::RefLost { reference: face.clone() };
                let block = self.blocks.iter_mut().find(|block| block.has_face(&face.name)).ok_or_else(lost)?;
                block.volume *= 0.99;
            }
            FeatureKind::LinearPattern { source, axis, spacing, count, second } => {
                let step = self.axis(axis)?.1 * *spacing;
                let (across, rows) = match second {
                    Some(second) => (self.axis(&second.axis)?.1 * second.spacing, second.count),
                    None => (DVec3::ZERO, 1),
                };
                let places = (0..rows).flat_map(|row| (0..*count).map(move |copy| (copy, row))).skip(1);
                self.repeat(
                    id,
                    source,
                    places.map(|(copy, row)| {
                        let at = DAffine3::from_translation(step * f64::from(copy) + across * f64::from(row));
                        if row == 0 {
                            (copy.to_string(), copy - 1, at)
                        } else {
                            (format!("{copy}x{row}"), row * MAX_PATTERN_COUNT + copy, at)
                        }
                    }),
                );
            }
            FeatureKind::CircularPattern { source, count, .. } => {
                self.repeat(id, source, (1..*count).map(|copy| (copy.to_string(), copy - 1, DAffine3::IDENTITY)));
            }
            FeatureKind::Mirror { source, plane } => {
                self.repeat(id, source, std::iter::once(("1".to_owned(), 0, self.mirrored(plane)?)));
            }
            FeatureKind::MoveBodies { bodies, motion, copies } => {
                let motion = match motion {
                    BodyMotion::Move { x, y, z } => DAffine3::from_translation(DVec3::new(*x, *y, *z)),
                    BodyMotion::Turn { axis, angle } => {
                        let (at, along) = self.axis(axis)?;
                        let turn = DAffine3::from_axis_angle(along, angle.to_radians());
                        DAffine3::from_translation(at) * turn * DAffine3::from_translation(-at)
                    }
                    BodyMotion::Mirror { plane } => self.mirrored(plane)?,
                    BodyMotion::Scale { factor } => DAffine3::from_scale(DVec3::splat(*factor)),
                };
                for (position, body) in (0..).zip(bodies) {
                    let block = self.target(Some(*body))?;
                    if *copies == 0 {
                        *block = block.moved(&motion);
                        continue;
                    }
                    let (original, mut at) = (block.clone(), motion);
                    for copy in 1..=*copies {
                        let body = BodyId { feature: id, index: position * MAX_BODY_COPIES + copy - 1 };
                        self.blocks.push(original.moved(&at).copied(body, &format!("{id}/copy/{copy}")));
                        at = motion * at;
                    }
                }
            }
            FeatureKind::SplitBody { body, plane, keep } => {
                let [origin, x, y] = frame(plane, self)?;
                let (normal, block) = (x.cross(y), self.target(Some(*body))?);
                let Some([mut front, mut back]) = block.halves(origin, normal) else {
                    return rejected("the plane does not go through the body");
                };
                if *keep == KeptHalves::Both {
                    back = back.copied(BodyId { feature: id, index: 0 }, &format!("{id}/back"));
                }
                *front.face_toward(-normal) = format!("{id}/cut/front");
                *back.face_toward(normal) = format!("{id}/cut/back");
                *block = if *keep == KeptHalves::Back { back.clone() } else { front };
                if *keep == KeptHalves::Both {
                    self.blocks.push(back);
                }
            }
            FeatureKind::Boolean { target, tools, operation } => {
                for tool in tools {
                    let index = self.blocks.iter().position(|block| block.body == *tool);
                    let tool = index.map(|index| self.blocks.remove(index)).ok_or_else(no_body)?;
                    let target = Some(*target);
                    let operation = match operation {
                        BooleanOperation::Union => BodyOperation::Join { target },
                        BooleanOperation::Cut => BodyOperation::Cut { target },
                        BooleanOperation::Intersect => BodyOperation::Intersect { target },
                    };
                    self.combine(tool, operation)?;
                }
            }
            FeatureKind::Imported { .. } => self.blocks.push(block_of_file(id, import.unwrap_or_default())?),
        }
        Ok(())
    }

    pub fn face_frame(&self, name: &str) -> Option<(DVec3, DVec3, DVec3)> {
        self.blocks.iter().find_map(|block| {
            let face = block.faces.iter().position(|face| face == name)?;
            Some(block.face_frame(face))
        })
    }

    /// How far the face lies in front of the sketch.
    fn way_to(&self, sketch: FeatureId, face: &ShapeRef, way: f64) -> Result<f64, KernelError> {
        let lost = || KernelError::RefLost { reference: face.clone() };
        let (at, ..) = self.face_frame(&face.name).ok_or_else(lost)?;
        let sketch = self.footprint(sketch)?;
        let distance = (at - sketch.origin).dot(sketch.normal) * way;
        if distance > 0.0 { Ok(distance) } else { rejected("the face does not lie in front of the sketch") }
    }

    /// Where an axis passes through, and its direction.
    pub fn axis(&self, axis: &AxisRef) -> Result<(DVec3, DVec3), KernelError> {
        Ok(match axis {
            AxisRef::X => (DVec3::ZERO, DVec3::X),
            AxisRef::Y => (DVec3::ZERO, DVec3::Y),
            AxisRef::Z => (DVec3::ZERO, DVec3::Z),
            AxisRef::SketchLine { sketch, .. } => {
                let plane = self.footprint(*sketch)?.plane();
                (DVec3::from_array(plane.origin), DVec3::from_array(plane.x_direction))
            }
            AxisRef::Edge { edge } => {
                let lost = || KernelError::RefLost { reference: edge.clone() };
                let side = self.blocks.iter().find_map(|block| block.shape(edge)).ok_or_else(lost)?;
                (side.min, side.size().normalize())
            }
        })
    }

    fn footprint(&self, sketch: FeatureId) -> Result<&Footprint, KernelError> {
        self.footprints.get(&sketch).ok_or(KernelError::UnknownState)
    }

    fn target(&mut self, target: Option<BodyId>) -> Result<&mut Block, KernelError> {
        let block = match target {
            Some(body) => self.blocks.iter_mut().find(|block| block.body == body),
            None => self.blocks.last_mut(),
        };
        block.ok_or_else(no_body)
    }

    /// The box around all `sketches`, moved `from` and `to` along the first one's normal.
    fn swept(&self, id: FeatureId, sketches: &[FeatureId], from: f64, to: f64) -> Result<Block, KernelError> {
        let mut corners = Vec::new();
        let mut normal = DVec3::Z;
        for sketch in sketches.iter().rev() {
            let footprint = self.footprint(*sketch)?;
            corners.extend(footprint.corners(from)?);
            corners.extend(footprint.corners(to)?);
            normal = footprint.normal;
        }
        let (min, max) = bounds(corners.into_iter());
        if (max - min).min_element() <= 0.0 {
            return rejected("the result has no thickness");
        }
        let up = if to < from { -normal } else { normal };
        Ok(block(id, min, max, up))
    }

    fn combine(&mut self, solid: Block, operation: BodyOperation) -> Result<(), KernelError> {
        match operation {
            BodyOperation::NewBody => self.blocks.push(solid),
            BodyOperation::Join { target } => {
                let block = self.target(target)?;
                block.volume += solid.volume - block.shared_volume(&solid);
                (block.min, block.max) = (block.min.min(solid.min), block.max.max(solid.max));
            }
            BodyOperation::Cut { target } => {
                let block = self.target(target)?;
                if solid.min.cmple(block.min).all() && solid.max.cmpge(block.max).all() {
                    return rejected("nothing is left of the body");
                }
                // What several cuts have in common goes off once for each of them.
                block.volume = (block.volume - block.shared_volume(&solid)).max(0.0);
            }
            BodyOperation::Intersect { target } => {
                let block = self.target(target)?;
                let shared = block.shared_volume(&solid);
                if shared <= 0.0 {
                    return rejected("the bodies do not overlap");
                }
                block.volume = shared;
                (block.min, block.max) = (block.min.max(solid.min), block.max.min(solid.max));
            }
        }
        Ok(())
    }

    fn blend(&mut self, id: FeatureId, role: &str, edge: &ShapeRef, size: f64) -> Result<(), KernelError> {
        let lost = || KernelError::RefLost { reference: edge.clone() };
        let block = self.blocks.iter_mut().find(|block| block.edge_names().any(|name| name == edge.name));
        let block = block.ok_or_else(lost)?;
        if size * 2.0 >= block.size().min_element() {
            return rejected(&format!("the {role} is too large for the body"));
        }
        let neighbor = edge.name.split('|').next().unwrap_or_default();
        block.blended.push((edge.name.clone(), format!("{id}/{role}/({})|{neighbor}", edge.name)));
        Ok(())
    }

    fn hollow(&mut self, openings: &[ShapeRef], thickness: f64, outward: bool) -> Result<(), KernelError> {
        for opening in openings {
            let lost = || KernelError::RefLost { reference: opening.clone() };
            let block = self.blocks.iter_mut().find(|block| block.has_face(&opening.name)).ok_or_else(lost)?;
            if outward {
                let inside = block.volume;
                (block.min, block.max) = (block.min - thickness, block.max + thickness);
                block.volume = block.size().element_product() - inside;
                continue;
            }
            let inside = block.size() - thickness * 2.0;
            if inside.min_element() <= 0.0 {
                return rejected("the walls are thicker than the body");
            }
            block.volume -= inside.element_product();
        }
        Ok(())
    }

    fn mirrored(&self, plane: &PlaneRef) -> Result<DAffine3, KernelError> {
        let [origin, x, y] = frame(plane, self)?;
        let normal = x.cross(y);
        let across = DMat3::from_cols(normal * normal.x, normal * normal.y, normal * normal.z);
        let flip = DMat3::IDENTITY - 2.0 * across;
        Ok(DAffine3::from_mat3_translation(flip, 2.0 * normal.dot(origin) * normal))
    }

    /// Copies the bodies that the `sources` made to places with a name, a number and a motion. Repeated cuts and joins
    /// leave the boxes as they are.
    fn repeat(&mut self, id: FeatureId, sources: &[FeatureId], places: impl Iterator<Item = (String, u32, DAffine3)>) {
        let is_repeated = |block: &&Block| sources.contains(&block.body.feature);
        let originals: Vec<_> = self.blocks.iter().filter(is_repeated).cloned().collect();
        for (name, number, at) in places {
            for (index, original) in (0..).zip(&originals) {
                let body = BodyId { feature: id, index: number * originals.len() as u32 + index };
                self.blocks.push(original.moved(&at).copied(body, &format!("{id}/copy/{name}")));
            }
        }
    }
}

/// Every file holds the same box.
pub(super) fn block_of_file(feature: FeatureId, file: &[u8]) -> Result<Block, KernelError> {
    if file.is_empty() {
        return Err(KernelError::ImportFailed { reason: "the file is empty".to_owned() });
    }
    Ok(block(feature, DVec3::ZERO, DVec3::splat(10.0), DVec3::Z))
}

/// `up` points from the start cap to the end cap.
fn block(feature: FeatureId, min: DVec3, max: DVec3, up: DVec3) -> Block {
    let axis = up.abs().max_position();
    let is_up = up[axis] > 0.0;
    let mut side = 0;
    let faces = std::array::from_fn(|face| {
        if face / 2 == axis {
            let end = if (face % 2 == 1) == is_up { "end" } else { "start" };
            return format!("{feature}/cap/{end}");
        }
        side += 1;
        format!("{feature}/side/{side}")
    });
    let body = BodyId { feature, index: 0 };
    Block { body, min, max, volume: (max - min).element_product(), faces, blended: Vec::new() }
}

fn no_body() -> KernelError {
    KernelError::Rejected { reason: "there is no body to work on".to_owned() }
}

fn rejected<T>(reason: &str) -> Result<T, KernelError> {
    Err(KernelError::Rejected { reason: reason.to_owned() })
}
