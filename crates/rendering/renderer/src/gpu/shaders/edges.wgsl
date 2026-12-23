// Each instance is one straight piece of an edge, drawn as a strip of constant width on screen.
@vertex
fn edge(@builtin(vertex_index) corner: u32, @location(0) start: vec3f, @location(1) end: vec3f) -> @builtin(position) vec4f {
    var a = (frame.view * (body.transform * vec4f(start, 1.0))).xyz;
    var b = (frame.view * (body.transform * vec4f(end, 1.0))).xyz;
    let lift = frame.line_lift * style.lift;
    if frame.is_perspective == 1u {
        // Points behind the viewer have no place on screen, so the piece is cut at the near plane.
        if a.z > -frame.near && b.z < -frame.near {
            a = mix(a, b, (a.z + frame.near) / (a.z - b.z));
        } else if b.z > -frame.near && a.z < -frame.near {
            b = mix(b, a, (b.z + frame.near) / (b.z - a.z));
        }
        a *= 1.0 - lift;
        b *= 1.0 - lift;
    } else {
        a.z += lift;
        b.z += lift;
    }
    let from_clip = frame.projection * vec4f(a, 1.0);
    let to_clip = frame.projection * vec4f(b, 1.0);

    let along = (to_clip.xy / to_clip.w - from_clip.xy / from_clip.w) * frame.viewport;
    let size = length(along);
    let direction = select(vec2f(1.0, 0.0), along / max(size, 1e-20), size > 1e-6);
    let half_width = style.line_width * frame.pixel_ratio * 0.5;

    let is_end = (corner & 1u) == 1u;
    let side = select(-1.0, 1.0, corner >= 2u);
    // Reaching past both ends closes the notches between the pieces of a curve.
    let offset = direction * select(-0.5, 0.5, is_end) + vec2f(-direction.y, direction.x) * side;
    let clip = select(from_clip, to_clip, is_end);
    return vec4f(clip.xy + offset * half_width * 2.0 / frame.viewport * clip.w, clip.zw);
}

@fragment
fn colored() -> @location(0) vec4f {
    return style.color;
}
