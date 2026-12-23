struct Gradient {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
}

// One triangle that covers the picture. Its colours are chosen so that the picture runs from top to bottom.
@vertex
fn gradient(@builtin(vertex_index) corner: u32) -> Gradient {
    let x = select(-1.0, 3.0, corner == 1u);
    let y = select(-1.0, 3.0, corner == 2u);
    var out: Gradient;
    out.position = vec4f(x, y, 0.0, 1.0);
    out.color = mix(frame.background_bottom, frame.background_top, (y + 1.0) * 0.5);
    return out;
}

@fragment
fn backdrop(in: Gradient) -> @location(0) vec4f {
    return in.color;
}
