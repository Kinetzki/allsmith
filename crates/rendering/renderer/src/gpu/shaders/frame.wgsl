struct Frame {
    view: mat4x4f,
    projection: mat4x4f,
    background_top: vec4f,
    background_bottom: vec4f,
    // Device pixels.
    viewport: vec2f,
    pixel_ratio: f32,
    // Moves lines toward the viewer: a distance, or in perspective a share of the depth.
    line_lift: f32,
    near: f32,
    is_perspective: u32,
    // Millimetres. What rises no further than this above the section only touches it.
    section_margin: f32,
    // The factors for x, y, z and 1 that add up to how far in front of the section a point of the world lies.
    section: vec4f,
}

struct Body {
    transform: mat4x4f,
    normal: mat3x3f,
    color: vec4f,
    // 1 when the transform mirrors, which swaps the front and back of triangles.
    is_mirrored: u32,
}

struct Style {
    color: vec4f,
    // CSS pixels.
    line_width: f32,
    // Multiplies `frame.line_lift`.
    lift: f32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> body: Body;
@group(2) @binding(0) var<uniform> style: Style;
