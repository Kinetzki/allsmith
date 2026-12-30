//! Hands the curves of sketches to OCCT.

use allsmith_doc_model::Point2;
use allsmith_occt_bridge as occt;
use allsmith_sketch_outline::{Curve, Loop, Region, Segment, SegmentKind};

/// The curves of all regions in the order in which `regions` hands them over.
pub fn curves(regions: &[Region]) -> impl Iterator<Item = &Curve> {
    regions.iter().flat_map(Region::loops).flat_map(|line| &line.curves)
}

pub fn regions(regions: &[Region]) -> Vec<occt::Region> {
    let line = |line: &Loop| occt::Loop { segments: segments(line.segments()) };
    regions.iter().map(|region| occt::Region { loops: region.loops().map(line).collect() }).collect()
}

pub fn segments<'a>(segments: impl IntoIterator<Item = &'a Segment>) -> Vec<occt::Segment> {
    segments.into_iter().map(segment).collect()
}

pub fn polygon(corners: &[Point2]) -> occt::Region {
    let next = corners.iter().cycle().skip(1);
    let segments = corners.iter().zip(next).map(|(start, end)| occt::Segment {
        kind: occt::SegmentKind::Line,
        start: *start,
        end: *end,
        center: [0.0; 2],
        radius: 0.0,
        clockwise: false,
    });
    occt::Region { loops: vec![occt::Loop { segments: segments.collect() }] }
}

fn segment(segment: &Segment) -> occt::Segment {
    let Segment { kind, start, end, center, radius, clockwise } = *segment;
    let kind = match kind {
        SegmentKind::Line => occt::SegmentKind::Line,
        SegmentKind::Arc => occt::SegmentKind::Arc,
        SegmentKind::Circle => occt::SegmentKind::Circle,
    };
    occt::Segment { kind, start, end, center, radius, clockwise }
}
