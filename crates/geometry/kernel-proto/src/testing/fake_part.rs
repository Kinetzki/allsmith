//! What each feature does to a part made of boxes.

use std::{collections::BTreeMap, f64::consts::PI};

use allsmith_doc_model::{
    AxisRef, BodyId, BodyOperation, BooleanOperation, ExtrudeDirection, ExtrudeEnd, Feature, FeatureId, FeatureKind,
    HoleDepth, ShapeRef,
};
use glam::DVec3;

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
            FeatureKind::LinearPattern { source, axis, spacing, count } => {
                let step = self.axis(axis)?.1 * *spacing;
                self.repeat(id, *source, *count - 1, |copy, at| at + step * f64::from(copy));
            }
            FeatureKind::CircularPattern { source, count, .. } => {
                self.repeat(id, *source, *count - 1, |_, at| at);
            }
            FeatureKind::Mirror { source, plane } => {
                let [origin, x, y] = frame(plane, self)?;
                let normal = x.cross(y);
                self.repeat(id, *source, 1, |_, at| at - normal * (2.0 * (at - origin).dot(normal)));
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
                block.volume -= block.shared_volume(&solid);
                if block.volume <= 0.0 {
                    return rejected("nothing is left of the body");
                }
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

    /// Copies the bodies that `source` made. Repeated cuts and joins leave the boxes as they are.
    fn repeat(&mut self, id: FeatureId, source: FeatureId, copies: u32, place: impl Fn(u32, DVec3) -> DVec3) {
        let originals: Vec<_> = self.blocks.iter().filter(|block| block.body.feature == source).cloned().collect();
        let copies = (1..=copies).flat_map(|copy| originals.iter().map(move |original| (copy, original)));
        for (index, (copy, original)) in copies.enumerate() {
            let (min, max) = bounds([place(copy, original.min), place(copy, original.max)].into_iter());
            let body = BodyId { feature: id, index: index as u32 };
            let faces = original.faces.clone().map(|face| format!("{id}/copy/{copy}/({face})"));
            self.blocks.push(Block { body, min, max, volume: original.volume, faces, blended: Vec::new() });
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
