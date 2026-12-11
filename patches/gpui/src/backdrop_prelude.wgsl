// Prelude of every backdrop shader (patch of vetro). The renderer puts this before the
// shader's own source, which must define:
//
//     fn fs_backdrop(input: BackdropVarying) -> vec4<f32>
//
// returning a premultiplied colour. Colours are in the space of the window's target,
// which GPUI keeps gamma-encoded (an 8-bit unorm, not sRGB): what `backdrop_sample`
// returns can be written back unchanged.

struct BackdropFrame {
    // The window's target, in device pixels.
    viewport_size: vec2<f32>,
    // The primitive's bounds, in device pixels.
    origin: vec2<f32>,
    size: vec2<f32>,
    // The content mask, in device pixels.
    mask_origin: vec2<f32>,
    mask_size: vec2<f32>,
    // Levels of the backdrop's mip chain.
    mip_count: f32,
    // 1 when the target holds premultiplied alpha.
    premultiplied: f32,
}

@group(0) @binding(0) var<uniform> frame: BackdropFrame;
@group(0) @binding(1) var<uniform> params: array<vec4<f32>, 256>;
@group(0) @binding(2) var backdrop_texture: texture_2d<f32>;
@group(0) @binding(3) var backdrop_sampler: sampler;

struct BackdropVarying {
    @builtin(position) position: vec4<f32>,
    // Device pixels from the bounds' top left corner.
    @location(0) local: vec2<f32>,
}

@vertex
fn vs_backdrop(@builtin(vertex_index) vertex_id: u32) -> BackdropVarying {
    let unit = vec2<f32>(f32(vertex_id & 1u), 0.5 * f32(vertex_id & 2u));
    let low = max(frame.origin, frame.mask_origin);
    let high = max(low, min(frame.origin + frame.size, frame.mask_origin + frame.mask_size));
    let device = mix(low, high, unit);
    var out: BackdropVarying;
    out.position = vec4<f32>(device / frame.viewport_size * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.local = device - frame.origin;
    return out;
}

// What the window drew beneath, at a point in device pixels of the window, from the mip
// level `lod` (0 is sharp; each level halves the resolution).
fn backdrop_sample(device: vec2<f32>, lod: f32) -> vec4<f32> {
    return textureSampleLevel(backdrop_texture, backdrop_sampler, device / frame.viewport_size, lod);
}

@fragment
fn fs_main(input: BackdropVarying) -> @location(0) vec4<f32> {
    return fs_backdrop(input);
}
