use allsmith_kernel_proto::Topology;

use super::shapes::{arc, cylinder, line, plane, topology};

/// A plate from the origin to `[w, d, h]` with a round hole through it along Z at (30, 5),
/// away from both middles so that a mirrored or turned view cannot pass for the right one.
pub fn block([w, d, h]: [f64; 3], hole_radius: f64) -> Topology {
    let faces = vec![
        plane("left", [0.0, d / 2.0, h / 2.0], [-1.0, 0.0, 0.0]),
        plane("right", [w, d / 2.0, h / 2.0], [1.0, 0.0, 0.0]),
        plane("front", [w / 2.0, 0.0, h / 2.0], [0.0, -1.0, 0.0]),
        plane("back", [w / 2.0, d, h / 2.0], [0.0, 1.0, 0.0]),
        plane("bottom", [w / 2.0, d / 2.0, 0.0], [0.0, 0.0, -1.0]),
        plane("top", [w / 2.0, d / 2.0, h], [0.0, 0.0, 1.0]),
        cylinder("hole", [30.0, 5.0, h / 2.0], [0.0, 0.0, 1.0], hole_radius),
    ];
    let edges = vec![
        line([0.0, 0.0, 0.0], [w, 0.0, 0.0], ["bottom", "front"]),
        line([0.0, d, 0.0], [w, d, 0.0], ["back", "bottom"]),
        line([0.0, 0.0, h], [w, 0.0, h], ["front", "top"]),
        line([0.0, d, h], [w, d, h], ["back", "top"]),
        line([0.0, 0.0, 0.0], [0.0, d, 0.0], ["bottom", "left"]),
        line([w, 0.0, 0.0], [w, d, 0.0], ["bottom", "right"]),
        line([0.0, 0.0, h], [0.0, d, h], ["left", "top"]),
        line([w, 0.0, h], [w, d, h], ["right", "top"]),
        line([0.0, 0.0, 0.0], [0.0, 0.0, h], ["front", "left"]),
        line([w, 0.0, 0.0], [w, 0.0, h], ["front", "right"]),
        line([0.0, d, 0.0], [0.0, d, h], ["back", "left"]),
        line([w, d, 0.0], [w, d, h], ["back", "right"]),
        arc([30.0, 5.0, h], hole_radius, [0.0, 360.0], ["hole", "top"]),
        arc([30.0, 5.0, 0.0], hole_radius, [0.0, 360.0], ["bottom", "hole"]),
    ];
    topology(faces, edges)
}

/// 10 wide at the bottom and 30 at the top, 10 high and 10 deep, with the lower left edge at the
/// origin. Its sides lean out by 45°.
pub fn trough() -> Topology {
    let lean = std::f64::consts::FRAC_1_SQRT_2;
    let faces =
        vec![plane("bottom", [5.0, 5.0, 0.0], [0.0, 0.0, -1.0]), plane("right", [15.0, 5.0, 5.0], [lean, 0.0, -lean])];
    let sides = ["bottom", "right", "top", "left"];
    let corners = [[0.0, 0.0], [10.0, 0.0], [20.0, 10.0], [-10.0, 10.0]];
    let edges = (0..4).flat_map(|side| {
        let next = (side + 1) % 4;
        let at = |[x, z]: [f64; 2], y: f64| [x, y, z];
        [
            line(at(corners[side], 0.0), at(corners[next], 0.0), [sides[side], "front"]),
            line(at(corners[side], 10.0), at(corners[next], 10.0), [sides[side], "back"]),
            line(at(corners[next], 0.0), at(corners[next], 10.0), [sides[side], sides[next]]),
        ]
    });
    topology(faces, edges.collect())
}

/// A ramp along X, 10 deep, that rises from the origin at `degrees` over a length of 40.
pub fn wedge(degrees: f64) -> Topology {
    let angle = degrees.to_radians();
    let height = 40.0 * angle.tan();
    let faces = vec![
        plane("bottom", [20.0, 5.0, 0.0], [0.0, 0.0, -1.0]),
        plane("ramp", [20.0, 5.0, height / 2.0], [-angle.sin(), 0.0, angle.cos()]),
        plane("wall", [40.0, 5.0, height / 2.0], [1.0, 0.0, 0.0]),
    ];
    let edges = vec![
        line([0.0, 0.0, 0.0], [40.0, 0.0, 0.0], ["bottom", "front"]),
        line([0.0, 0.0, 0.0], [40.0, 0.0, height], ["front", "ramp"]),
        line([40.0, 0.0, 0.0], [40.0, 0.0, height], ["front", "wall"]),
        line([0.0, 10.0, 0.0], [40.0, 10.0, 0.0], ["back", "bottom"]),
        line([0.0, 10.0, 0.0], [40.0, 10.0, height], ["back", "ramp"]),
        line([40.0, 10.0, 0.0], [40.0, 10.0, height], ["back", "wall"]),
        line([0.0, 0.0, 0.0], [0.0, 10.0, 0.0], ["bottom", "ramp"]),
        line([40.0, 0.0, 0.0], [40.0, 10.0, 0.0], ["bottom", "wall"]),
        line([40.0, 0.0, height], [40.0, 10.0, height], ["ramp", "wall"]),
    ];
    topology(faces, edges)
}
