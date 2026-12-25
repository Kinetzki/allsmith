struct Surface {
    @invariant @builtin(position) position: vec4f,
    @location(0) view_position: vec3f,
    @location(1) normal: vec3f,
    // Linear.
    @location(2) @interpolate(flat) color: vec3f,
}

fn to_linear(srgb: vec3f) -> vec3f {
    return select(pow((srgb + 0.055) / 1.055, vec3f(2.4)), srgb / 12.92, srgb <= vec3f(0.04045));
}

// The alpha of `own_color` is 1 on faces that have a colour of their own, and 0 on the others.
@vertex
fn surface(@location(0) position: vec3f, @location(1) normal: vec3f, @location(2) own_color: vec4f) -> Surface {
    let view_position = frame.view * (body.transform * vec4f(position, 1.0));
    var out: Surface;
    out.position = frame.projection * view_position;
    out.view_position = view_position.xyz;
    out.normal = body.normal * normal;
    out.color = mix(body.color.rgb, to_linear(own_color.rgb), own_color.a);
    return out;
}

fn to_srgb(linear: vec3f) -> vec3f {
    let color = clamp(linear, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(color, vec3f(1.0 / 2.4)) - 0.055, color * 12.92, color <= vec3f(0.0031308));
}

@fragment
fn shaded(in: Surface, @builtin(front_facing) is_front: bool) -> @location(0) vec4f {
    let faces_viewer = is_front != (body.is_mirrored == 1u);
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
fn tinted() -> @location(0) vec4f {
    return style.color;
}
