use allsmith_occt_bridge::{Built, Frame, Loop, Region, Segment, SegmentKind, Shape, extrude, profile};

pub const GROUND: Frame = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0] };
pub const IDENTITY: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

pub fn line(start: [f64; 2], end: [f64; 2]) -> Segment {
    Segment { kind: SegmentKind::Line, start, end, center: [0.0; 2], radius: 0.0, clockwise: false }
}

pub fn arc(center: [f64; 2], radius: f64, start: [f64; 2], end: [f64; 2]) -> Segment {
    Segment { kind: SegmentKind::Arc, start, end, center, radius, clockwise: false }
}

pub fn polygon(points: &[[f64; 2]]) -> Region {
    let segments = (0..points.len()).map(|i| line(points[i], points[(i + 1) % points.len()])).collect();
    Region { loops: vec![Loop { segments }] }
}

pub fn rectangle(x: f64, y: f64) -> Region {
    polygon(&[[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]])
}

pub fn block(x: f64, y: f64, z: f64) -> Built {
    extrude(&profile(&GROUND, &[rectangle(x, y)]).unwrap().shape, [0.0, 0.0, z]).unwrap()
}

pub fn volume(shape: &Shape) -> f64 {
    shape.measure().unwrap().volume
}

pub fn assert_volume(shape: &Shape, expected: f64) {
    let volume = volume(shape);
    assert!((volume - expected).abs() < 1e-6 * expected, "volume {volume}, expected {expected}");
}
