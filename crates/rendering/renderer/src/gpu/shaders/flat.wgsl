struct Frame {
    // The place in the middle of the picture, in millimetres, as near as these numbers get to it.
    center: vec2f,
    // What is missing to the exact place, in device pixels.
    shift: vec2f,
    // Where the unit vectors along x and y point. Only a preview can be turned and mirrored.
    right: vec2f,
    up: vec2f,
    // Device pixels per millimetre.
    scale: vec2f,
    // Device pixels.
    viewport: vec2f,
    pixel_ratio: f32,
    // The part of a highlight's alpha that surfaces get. WebGL2 takes only structures whose size is a multiple of 16
    // bytes.
    @size(12) surface_highlight: f32,
}

struct Style {
    color: vec4f,
    // CSS pixels by which strokes are drawn wider than they are.
    growth: f32,
}

struct Grid {
    color: vec4f,
    // One of its points, in device pixels from the top left corner of the picture.
    origin: vec2f,
    // From one point to the next, in device pixels.
    distance: vec2f,
    // How large a point is, in device pixels.
    @size(16) size: f32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> style: Style;
// No shader uses both.
@group(1) @binding(0) var<uniform> grid: Grid;

// Device pixels from the middle of the picture, with y pointing up. The difference is taken first, because between
// close numbers it is exact, however far they are from the origin.
fn on_screen(place: vec2f) -> vec2f {
    let from_center = place - frame.center;
    return (frame.right * from_center.x + frame.up * from_center.y) * frame.scale + frame.shift;
}

fn from_pixels(pixel: vec2f) -> vec4f {
    return vec4f(pixel * 2.0 / frame.viewport, 0.0, 1.0);
}

// `growth` is in CSS pixels.
fn visible_stroke(corner: u32, start: vec2f, end: vec2f, width: f32, growth: f32, color: vec4f) -> Stroke {
    let visible_width = max(width * frame.scale.y, 1.0) + growth * frame.pixel_ratio;
    var out = stroke_corner(corner, on_screen(start), on_screen(end), visible_width, color);
    out.position = from_pixels(out.position.xy);
    return out;
}

@vertex
fn stroke(
    @builtin(vertex_index) corner: u32,
    @location(0) start: vec2f,
    @location(1) end: vec2f,
    @location(2) width: f32,
) -> Stroke {
    return visible_stroke(corner, start, end, width, style.growth, style.color);
}

@vertex
fn guide(
    @builtin(vertex_index) corner: u32,
    @location(0) start: vec2f,
    @location(1) end: vec2f,
    @location(2) width: f32,
    @location(3) color: vec4f,
) -> Stroke {
    return visible_stroke(corner, start, end, width, 0.0, color);
}

@vertex
fn surface(@location(0) corner: vec2f) -> @builtin(position) vec4f {
    return from_pixels(on_screen(corner));
}

@fragment
fn filled() -> @location(0) vec4f {
    return style.color;
}

// The shapes of a highlight overlap, and with ordinary blending the overlaps would be darker. So they only note in the
// alpha of the picture how much of it stays visible, the least counts, and `tint` then colours everything at once.
@fragment
fn rounded_mask(in: Stroke) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, 1.0 - style.color.a * coverage(in));
}

@fragment
fn filled_mask() -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, 1.0 - style.color.a * frame.surface_highlight);
}

// One triangle that covers the picture.
@vertex
fn everywhere(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    return vec4f(select(-1.0, 3.0, corner == 1u), select(-1.0, 3.0, corner == 2u), 0.0, 1.0);
}

@fragment
fn tint() -> @location(0) vec4f {
    return vec4f(style.color.rgb, 1.0);
}

// A point covers whole pixels, so that all of them look alike wherever they lie.
@fragment
fn grid_points(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let nearest = grid.origin + round((at.xy - grid.origin) / grid.distance) * grid.distance;
    let first = floor(nearest - grid.size / 2.0 + 0.5);
    let pixel = floor(at.xy);
    if any(pixel < first) || any(pixel >= first + grid.size) {
        discard;
    }
    return grid.color;
}
