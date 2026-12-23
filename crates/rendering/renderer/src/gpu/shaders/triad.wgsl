struct Stroke {
    @builtin(position) position: vec4f,
    // Pixels along and across the stroke, measured from its start.
    @location(0) place: vec2f,
    @location(1) @interpolate(flat) length: f32,
    @location(2) @interpolate(flat) half_width: f32,
    @location(3) color: vec4f,
}

// Endpoints and width are in device pixels, measured from the top left corner.
@vertex
fn stroke(
    @builtin(vertex_index) corner: u32,
    @location(0) start: vec2f,
    @location(1) end: vec2f,
    @location(2) color: vec4f,
    @location(3) width: f32,
) -> Stroke {
    let size = length(end - start);
    let direction = select(vec2f(1.0, 0.0), (end - start) / max(size, 1e-20), size > 1e-6);
    let reach = width * 0.5 + 1.0;
    let along = select(-reach, size + reach, (corner & 1u) == 1u);
    let across = select(-reach, reach, corner >= 2u);
    let pixel = start + direction * along + vec2f(-direction.y, direction.x) * across;

    var out: Stroke;
    out.position = vec4f(pixel.x / frame.viewport.x * 2.0 - 1.0, 1.0 - pixel.y / frame.viewport.y * 2.0, 0.0, 1.0);
    out.place = vec2f(along, across);
    out.length = size;
    out.half_width = width * 0.5;
    out.color = color;
    return out;
}

@fragment
fn rounded(in: Stroke) -> @location(0) vec4f {
    let past_end = in.place.x - clamp(in.place.x, 0.0, in.length);
    let distance = length(vec2f(past_end, in.place.y));
    return vec4f(in.color.rgb, in.color.a * clamp(in.half_width + 0.5 - distance, 0.0, 1.0));
}
