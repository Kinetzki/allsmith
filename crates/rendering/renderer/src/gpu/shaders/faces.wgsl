struct Surface {
    @invariant @builtin(position) position: vec4f,
    @location(0) view_position: vec3f,
    @location(1) normal: vec3f,
    // Linear.
    @location(2) @interpolate(flat) color: vec3f,
    // In front of the section, where nothing is shown.
    @location(3) height: f32,
}

// How much of its colour a body has where it is cut.
const CUT_SHADE: f32 = 0.35;

fn to_linear(srgb: vec3f) -> vec3f {
    return select(pow((srgb + 0.055) / 1.055, vec3f(2.4)), srgb / 12.92, srgb <= vec3f(0.04045));
}

// The alpha of `own_color` is 1 on faces that have a colour of their own, and 0 on the others.
fn place(position: vec3f, normal: vec3f, own_color: vec4f) -> Surface {
    let world_position = body.transform * vec4f(position, 1.0);
    let view_position = frame.view * world_position;
    var out: Surface;
    out.position = frame.projection * view_position;
    out.view_position = view_position.xyz;
    out.normal = body.normal * normal;
    out.color = mix(body.color.rgb, to_linear(own_color.rgb), own_color.a);
    out.height = dot(frame.section, world_position);
    return out;
}

@vertex
fn surface(@location(0) position: vec3f, @location(1) normal: vec3f, @location(2) own_color: vec4f) -> Surface {
    return place(position, normal, own_color);
}

// For the inside of a body. It is just near enough to win over another body that touches it from outside.
@vertex
fn inside(@location(0) position: vec3f, @location(1) normal: vec3f, @location(2) own_color: vec4f) -> Surface {
    var out = place(position, normal, own_color);
    var nearer = out.view_position;
    if frame.is_perspective == 1u {
        nearer *= 1.0 - frame.section_margin / max(-nearer.z, frame.near);
    } else {
        nearer.z += frame.section_margin;
    }
    out.position = frame.projection * vec4f(nearer, 1.0);
    return out;
}

fn to_srgb(linear: vec3f) -> vec3f {
    let color = clamp(linear, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(color, vec3f(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3f(0.0031308));
}

fn turns_to_viewer(is_front: bool) -> bool {
    return is_front != (body.is_mirrored == 1u);
}

fn lit(in: Surface, faces_viewer: bool) -> vec4f {
    let normal = in.normal / max(length(in.normal), 1e-20) * select(-1.0, 1.0, faces_viewer);
    let view_normal = (frame.view * vec4f(normal, 0.0)).xyz;
    let to_viewer = select(vec3f(0.0, 0.0, 1.0), -normalize(in.view_position), frame.is_perspective == 1u);

    // A headlight over the left shoulder gives the three visible sides of a box different tones.
    let light = normalize(vec3f(-0.45, 0.55, 1.0));
    let headlight = pow(max(dot(view_normal, light) * 0.5 + 0.5, 0.0), 2.0);
    let sky = normal.z * 0.5 + 0.5;
    let gloss = pow(max(dot(view_normal, normalize(light + to_viewer)), 0.0), 40.0);

    let lit = in.color * (0.12 + 0.72 * headlight + 0.30 * sky) + vec3f(0.05 * gloss);
    return vec4f(to_srgb(lit), body.color.a);
}

@fragment
fn shaded(in: Surface, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    return lit(in, turns_to_viewer(is_front));
}

@fragment
fn tinted() -> @location(0) vec4f {
    return style.color;
}

// The rest is for bodies that the section goes through.

@fragment
fn outer(in: Surface, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    if in.height > 0.0 || !turns_to_viewer(is_front) {
        discard;
    }
    return lit(in, true);
}

// Evenly coloured, because it stands for the flat face of the cut, which has no triangles. In a solid body the alpha
// of 0 keeps the lines behind it away.
@fragment
fn cut(in: Surface, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    if in.height > 0.0 || turns_to_viewer(is_front) {
        discard;
    }
    let alpha = select(0.0, body.color.a, body.color.a < 1.0);
    return vec4f(to_srgb(body.color.rgb * CUT_SHADE), alpha);
}

@fragment
fn tinted_outer(in: Surface, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    if in.height > 0.0 || !turns_to_viewer(is_front) {
        discard;
    }
    return style.color;
}

@fragment
fn tinted_cut(in: Surface, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    if in.height > 0.0 || turns_to_viewer(is_front) {
        discard;
    }
    return style.color;
}
