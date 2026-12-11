// The lens of the controls (switch knob, checkbox cap, slider thumb): a port to WGSL of the
// glass pass Liquid Glass UI draws them with (MIT, Bilal Abdullah Gürşen,
// github.com/bilalgursen/liquid-glass, `controls/glass/runtime.ts`), the hero slider's. A frosted
// pill at rest that turns to clear glass, bending what lies beneath, while it is held. The
// constants are theirs: centre flatness 1.4, normal strength 42, edge distortion 1.6, fresnel
// power 6, rim width 1.1. The darkening factors are raised to 1 / 2.2 because they act on
// gamma-encoded colour, as there.
//
// Lengths are in design units. `local` is measured from the lens centre, y down. The parameter
// layout is `KnobLens::params` in `vetro-core`. What is left out: the front layer (GPUI draws
// what lies above the glass itself).
//
// Runs after the backdrop prelude of the patched renderer (`backdrop_sample`, `frame`, `params`).

// Hermite smoothstep written out, so a reversed edge (a > b) is well defined, as in GLSL's.
fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn box_dist(p: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// The bevel's height field: 0 at the rim, 1 across the flat middle.
fn height(local: vec2<f32>, half: vec2<f32>, radius: f32, bevel: f32) -> f32 {
    let t = clamp(-box_dist(local, half, radius) / bevel, 0.0, 1.0);
    return sqrt(1.0 - pow(1.0 - pow(t, 0.7142857142857143), 2.0));
}

// Darkening by k on gamma-encoded colour.
fn dim(k: f32) -> f32 {
    return pow(clamp(k, 0.0, 1.0), 0.45454545454545453);
}

// What lies beneath, at a point of the canvas in design units, on the page where nothing is drawn.
fn under(at: vec2<f32>, unit: f32, size: vec2<f32>, surface: vec3<f32>, lod: f32) -> vec3<f32> {
    let device = clamp(at * unit, size * 0.0005, size * 0.9995);
    let c = backdrop_sample(frame.origin + device, max(lod, 0.0));
    return c.rgb + (1.0 - c.a) * surface;
}

fn fs_backdrop(input: BackdropVarying) -> vec4<f32> {
    let size = params[0].xy;
    let unit = params[0].z;
    let device_px = params[0].w;
    let center = params[1].xy;
    let stretch = params[1].zw;
    let half = params[2].xy;
    let radius = params[2].z;
    let bevel = params[2].w;
    let refract = params[3].x;
    let shift = vec2<f32>(params[3].y, 0.0);
    let mag = params[3].z;
    let disp_k = params[3].w;
    let blur_c = params[4].x;
    let blur_e = params[4].y;
    let blur_shift = params[4].z;
    let top_refl = params[4].w;
    let surface = params[5].rgb;
    let frost = params[5].w;
    let frost_center = params[6].rgb;
    let inner = params[6].w;
    let frost_edge = params[7].rgb;
    let rim = params[7].w;
    let light_dir = params[8].xy;
    let light_mix = params[8].z;
    let caustic = params[8].w;
    let light = params[9];
    let lens_on = params[10].x;
    let sh_soft = params[10].z;
    let sh_off = params[10].w;
    let sh_op = params[11].x;
    let opacity = params[11].y;

    let px = input.local;
    let p = px / unit;

    // The lens: this pixel from its centre, and how far outside its edge (negative inside).
    let local = (p - center) / stretch;
    let dist = box_dist(local, half, radius);

    // Surface normal from the bevel's height field.
    let h = height(local, half, radius, bevel);
    let hx = height(local + vec2<f32>(1.25, 0.0), half, radius, bevel);
    let hy = height(local + vec2<f32>(0.0, 1.25), half, radius, bevel);
    let normal = normalize(vec3<f32>(-(vec2<f32>(hx - h, hy - h) / 1.25) * 42.0, 1.0));
    let depth = clamp(1.0 - h, 0.0, 1.0);
    let edge = ss(bevel * 0.35, 0.0, -dist);
    let dx = box_dist(local + vec2<f32>(1.25, 0.0), half, radius);
    let dy = box_dist(local + vec2<f32>(0.0, 1.25), half, radius);
    // On the diagonal of a square both differences vanish: no direction there, rather than NaN.
    let grad = vec2<f32>(dx - dist, dy - dist);
    let dir = grad / max(length(grad), 1e-6);

    // Refraction with a slight colour split.
    let refr = -(dir * refract) * pow(edge, 1.6);
    let origin = center + shift;
    let magnified = local * (1.0 / (mag * h + 1.0));
    let disp = disp_k * 0.35;
    let lod = max(mix(blur_c, blur_e, pow(edge, 1.3)) + blur_shift, 0.0);
    var glass = vec3<f32>(
        under(origin + magnified + refr * (disp + 1.0), unit, size, surface, lod).r,
        under(origin + magnified + refr, unit, size, surface, lod).g,
        under(origin + magnified + refr * (1.0 - disp), unit, size, surface, lod).b,
    );

    // Top reflection.
    let nx = local.x / half.x;
    let top = ss(0.75, -0.05, local.y / half.y) * (nx * -0.12 + 1.0) * top_refl * 0.6 + 0.02;
    glass *= pow(clamp(vec3<f32>(1.0) - vec3<f32>(1.0, 1.0, 0.72) * top, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.45454545454545453));

    // The frosted pill of rest.
    glass = mix(glass, mix(frost_center, frost_edge, pow(depth, 1.6)), frost);

    // Inner shading.
    let up = clamp(-dir.y, 0.0, 1.0);
    let left = clamp(-dir.x, 0.0, 1.0);
    let right = clamp(dir.x, 0.0, 1.0);
    let down = clamp(dir.y, 0.0, 1.0);
    glass *= dim(1.0 - ss(bevel * -0.19, bevel * -0.024, dist) * (up + left * 0.6 + right * 0.3 + down * 0.15) * inner * 2.2);
    glass *= dim(1.0 - ss(bevel * -0.73, bevel * -0.13, dist) * left * inner * 2.0);
    let ring = (dist + bevel * 0.45) / (bevel * 0.26);
    glass *= dim(1.0 - exp(-(ring * ring)) * (right * 0.9 + up * 0.5 + left * 0.4 + down * 0.3) * inner * 1.5);

    // Rim light and fresnel; with a light that has a direction the rim leans a little its way.
    let light_cos = dot(dir, light_dir);
    let facing = clamp(light_cos, 0.0, 1.0);
    var rim_col = mix(vec3<f32>(1.0), mix(vec3<f32>(0.82, 0.9, 1.08), vec3<f32>(1.2, 0.95, 0.78), ss(0.1, -0.5, nx)), down * 0.6);
    let away = clamp(-light_cos, 0.0, 1.0);
    let lean = light_mix * 0.4;
    rim_col = mix(rim_col, vec3<f32>(0.12, 0.6, 1.2), mix(left, away, lean) * 0.85);
    let rim_w = max(device_px * 1.1, 1.0);
    let fall_y = exp(-pow(local.y / 30.0, 2.0));
    let studio = pow(right, 2.0) * fall_y * 0.9 + pow(down, 2.0) * 0.2 + pow(left, 2.0) * 0.55;
    let aimed = pow(facing, 2.0) * 0.9 + pow(away, 2.0) * 0.55;
    let rim_line = ss(rim_w * 1.6, 0.0, abs(dist + rim_w * 1.8));
    let fresnel = pow(clamp(1.0 - normal.z, 0.0, 1.0), 6.0) * mix(right, facing, lean) * 0.02;
    glass += rim_col * (rim_line * mix(studio, aimed, lean) * rim + fresnel);

    // Caustic.
    glass += vec3<f32>(1.0, 0.92, 0.86) * ss(0.72, 0.98, depth) * down * caustic;

    // Pointer light: white over the glass, strongest under the press, gone at its radius.
    glass = mix(glass, vec3<f32>(1.0), light.w * max(1.0 - length(p - center - light.xy) / max(light.z, 0.001), 0.0));

    // The edge of the lens, one pixel soft.
    let aa = max(fwidth(dist), 0.0001);
    let mask = ss(aa, -aa, dist) * lens_on;

    // The drop shadow (tight and ambient), close to the glass and faded at the canvas border.
    let near = box_dist(local - vec2<f32>(0.0, sh_off), half, radius);
    let far = box_dist(local - vec2<f32>(0.0, sh_off * 1.6), half, radius);
    let shadow = (1.0 - ss(-6.0, sh_soft, near)) * sh_op + (1.0 - ss(-10.0, sh_soft * 1.5, far)) * sh_op;
    let border = min(min(px.x, px.y), min(size.x - px.x, size.y - px.y));
    let shade = clamp(shadow * (ss(-0.1, 0.9, local.y / half.y) * 0.92 + 0.08) * ss(-4.0, 14.0, dist), 0.0, 0.85)
        * ss(0.0, 14.0, border) * lens_on;
    let keep = pow(clamp(1.0 - shade, 0.0, 1.0), 0.45454545454545453);

    // Premultiplied: outside, black at the shadow's alpha; inside, the glass.
    let col = mix(vec4<f32>(0.0, 0.0, 0.0, 1.0 - keep), vec4<f32>(clamp(glass, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0), mask);
    return col * opacity;
}
