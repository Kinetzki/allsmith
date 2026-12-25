struct Stroke {
    @builtin(position) position: vec4f,
    // Pixels along and across the stroke, measured from its start.
    @location(0) place: vec2f,
    @location(1) @interpolate(flat) length: f32,
    @location(2) @interpolate(flat) half_width: f32,
    @location(3) color: vec4f,
}

// One corner of the strip that a stroke with round ends is drawn in. Its position is still in pixels, like the ends.
fn stroke_corner(corner: u32, start: vec2f, end: vec2f, width: f32, color: vec4f) -> Stroke {
    let size = length(end - start);
    let direction = select(vec2f(1.0, 0.0), (end - start) / max(size, 1e-20), size > 1e-6);
    let reach = width * 0.5 + 1.0;
    let along = select(-reach, size + reach, (corner & 1u) == 1u);
    let across = select(-reach, reach, corner >= 2u);
    let pixel = start + direction * along + vec2f(-direction.y, direction.x) * across;

    var out: Stroke;
    out.position = vec4f(pixel, 0.0, 1.0);
    out.place = vec2f(along, across);
    out.length = size;
    out.half_width = width * 0.5;
    out.color = color;
    return out;
}

// How much of a pixel the stroke covers.
fn coverage(in: Stroke) -> f32 {
    let past_end = in.place.x - clamp(in.place.x, 0.0, in.length);
    let distance = length(vec2f(past_end, in.place.y));
    return clamp(in.half_width + 0.5 - distance, 0.0, 1.0);
}

@fragment
fn rounded(in: Stroke) -> @location(0) vec4f {
    return vec4f(in.color.rgb, in.color.a * coverage(in));
}
