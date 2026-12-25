// Endpoints and width are in device pixels, measured from the top left corner.
@vertex
fn stroke(
    @builtin(vertex_index) corner: u32,
    @location(0) start: vec2f,
    @location(1) end: vec2f,
    @location(2) color: vec4f,
    @location(3) width: f32,
) -> Stroke {
    var out = stroke_corner(corner, start, end, width, color);
    let pixel = out.position.xy;
    out.position = vec4f(pixel.x / frame.viewport.x * 2.0 - 1.0, 1.0 - pixel.y / frame.viewport.y * 2.0, 0.0, 1.0);
    return out;
}
