// The glass: a port to WGSL of the lens of Liquid Glass UI (MIT, Bilal Abdullah Gürşen,
// github.com/bilalgursen/liquid-glass, `engine.ts`), which takes its bezel optics from Glisse
// (MIT, Kelvin Zhang, github.com/0kzh/glisse). The constants are theirs: the look comes from
// them. What is left out for now: the colour of a neighbour across a bridge (COHESION), the frost's
// own smaller pass, and the front layer (GPUI draws text above the glass itself).
//
// Lengths are in design units: the shading is designed for a lens 120 units tall. `local` is
// measured from the lens centre, y down. The parameter layout is `Params` in `vetro-core`.
//
// Runs after the backdrop prelude of the patched renderer (`backdrop_sample`, `frame`, `params`).

var<private> P_UNIT: f32;
var<private> P_CSS_PX: f32;
var<private> P_DEVICE_PX: f32;
var<private> P_TEXTURED: f32;
var<private> P_CENTER: vec2<f32>;
var<private> P_HALF: vec2<f32>;
var<private> P_CORNERS: vec4<f32>;
var<private> P_FIELD_CORNERS: vec4<f32>;
var<private> P_BODY_X: f32;
var<private> P_BEVEL: f32;
var<private> P_BAND: f32;
var<private> P_DROP_COUNT: f32;
var<private> P_DROP: vec3<f32>;
var<private> P_BLOB: vec4<f32>;
var<private> P_BLOB_SHAPE: vec2<f32>;
var<private> P_BLOB_NECK: vec2<f32>;
var<private> P_BLOB_FADE: vec2<f32>;
var<private> P_SURFACE: vec3<f32>;

fn load_params() {
    P_UNIT = params[0].x;
    P_CSS_PX = params[0].y;
    P_DEVICE_PX = params[0].z;
    P_TEXTURED = params[0].w;
    P_CENTER = params[1].xy;
    P_HALF = params[1].zw;
    P_CORNERS = params[2];
    P_FIELD_CORNERS = params[3];
    P_BODY_X = params[4].x;
    P_BEVEL = params[4].y;
    P_BAND = params[4].z;
    P_DROP_COUNT = params[4].w;
    P_DROP = params[5].xyz;
    P_BLOB = params[10];
    P_BLOB_SHAPE = params[11].xy;
    P_BLOB_NECK = params[11].zw;
    P_BLOB_FADE = params[12].xy;
    P_SURFACE = params[16].rgb;
}

// Design units of the lens -> device pixels of the window.
fn to_device(d: vec2<f32>) -> vec2<f32> {
    return frame.origin + d * P_UNIT;
}

fn backdrop(d: vec2<f32>, lod: f32) -> vec3<f32> {
    let c = backdrop_sample(to_device(d), max(lod, 0.0));
    return c.rgb + (1.0 - c.a) * P_SURFACE;
}

// Frosted glass: the backdrop under a gaussian blur of deviation sigma (design units), from 32
// taps on a golden-angle spiral out to 2.5 deviations, each from a mip about as wide as the gap
// between taps.
fn frosted(p: vec2<f32>, sigma: f32) -> vec3<f32> {
    let lod = max(log2(sigma * 0.8 * P_UNIT) - 0.5, 0.0);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 32; i++) {
        let f = f32(i) + 0.5;
        let r = sqrt(f / 32.0) * 2.5 * sigma;
        let a = f * 2.39996323;
        let w = exp(-0.5 * r * r / (sigma * sigma));
        sum += backdrop(p + r * vec2<f32>(cos(a), sin(a)), lod) * w;
        total += w;
    }
    return sum / total;
}

// The sharp bend: the backdrop at p pushed by bend, its colours split slightly.
fn bent(p: vec2<f32>, bend: vec2<f32>, split: f32, lod: f32) -> vec3<f32> {
    return vec3<f32>(
        backdrop(p + bend * (1.0 + split), lod).r,
        backdrop(p + bend, lod).g,
        backdrop(p + bend * (1.0 - split), lod).b,
    );
}

fn round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// A rounded box with its own radius in each corner: top left, top right, bottom right, bottom left.
fn body_rect(p: vec2<f32>, r: vec4<f32>) -> f32 {
    var radius = r.x;
    if (p.x < 0.0) {
        radius = select(r.w, r.x, p.y < 0.0);
    } else {
        radius = select(r.z, r.y, p.y < 0.0);
    }
    return round_rect(p, P_HALF, radius);
}

fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (a - b) / k, 0.0, 1.0);
    return mix(a, b, h) - k * h * (1.0 - h);
}

// The body, smoothly unioned with a separating droplet and a row of droplets.
fn body_shape(p: vec2<f32>) -> f32 {
    var body = body_rect(p - vec2<f32>(P_BODY_X, 0.0), P_CORNERS);
    if (P_DROP.y > 0.0) {
        body = melt(length(p - vec2<f32>(P_DROP.x, 0.0)) - P_DROP.y, body, max(P_DROP.z, 1e-3));
    }
    for (var i = 0; i < 4; i++) {
        if (f32(i) >= P_DROP_COUNT) {
            break;
        }
        let drop = params[6 + i];
        body = melt(length(p - drop.xy) - drop.z, body, max(drop.w, 1e-3));
    }
    return body;
}

fn blob_soft(p: vec2<f32>) -> f32 {
    var k = P_BLOB_SHAPE.y;
    if (P_BLOB_NECK.y > 0.0) {
        let n = (p.x - P_BLOB_NECK.x) / P_BLOB_NECK.y;
        k *= exp(0.2 - sqrt(n * n + 0.04));
    }
    if (P_BLOB_FADE.x > 0.0) {
        let back = smoothstep(-P_HALF.y, -P_HALF.y + 2.0 * P_HALF.y * max(P_BLOB_FADE.y, 0.01), p.y * sign(P_BLOB.y));
        k *= mix(1.0, back, P_BLOB_FADE.x);
    }
    return max(k, 1e-3);
}

// The glass this one melts into (COHESION): up to four rounded boxes, params[32..36] their
// centres and half sizes, params[36..40] their radii and bridge softness, params[31].w how many.
fn near_box(p: vec2<f32>, i: i32) -> f32 {
    let b = params[32 + i];
    return round_rect(p - b.xy, b.zw, params[36 + i].x);
}

fn with_nears(p: vec2<f32>, s: f32) -> f32 {
    var d = s;
    for (var i = 0; i < 4; i++) {
        if (f32(i) >= params[31].w) {
            break;
        }
        d = melt(near_box(p, i), d, max(params[36 + i].y, 1e-3));
    }
    return d;
}

// Melted, both glasses draw one body: this one draws only what is nearer to it than to them.
fn theirs(p: vec2<f32>) -> bool {
    let own = body_rect(p - vec2<f32>(P_BODY_X, 0.0), P_CORNERS);
    for (var i = 0; i < 4; i++) {
        if (f32(i) >= params[31].w) {
            break;
        }
        if (near_box(p, i) < own) {
            return true;
        }
    }
    return false;
}

fn shape(p: vec2<f32>) -> f32 {
    let s = with_nears(p, body_shape(p));
    if (P_BLOB_SHAPE.y <= 0.0) {
        return s;
    }
    return melt(round_rect(p - P_BLOB.xy, P_BLOB.zw, P_BLOB_SHAPE.x), s, blob_soft(p));
}

// The body with corners at least as round as the bend is deep.
fn field(p: vec2<f32>) -> f32 {
    var f = with_nears(p, body_rect(p - vec2<f32>(P_BODY_X, 0.0), P_FIELD_CORNERS));
    if (P_BLOB_SHAPE.y > 0.0) {
        f = melt(round_rect(p - P_BLOB.xy, P_BLOB.zw, P_BLOB_SHAPE.x), f, blob_soft(p));
    }
    return f;
}

// The reference darkens linear colour; on gamma-encoded values the same factor is k^(1/2.2).
fn dim(k: f32) -> f32 {
    return pow(clamp(k, 0.0, 1.0), 1.0 / 2.2);
}

fn dim3(k: vec3<f32>) -> vec3<f32> {
    return pow(clamp(k, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

fn height(p: vec2<f32>, bevel: f32) -> f32 {
    let t = pow(clamp(-shape(p) / bevel, 0.0, 1.0), 1.0 / 1.4);
    return sqrt(1.0 - (1.0 - t) * (1.0 - t));
}

fn radial_ratio(d: f32) -> f32 {
    let edge_band = params[23].y;
    return clamp(1.0 - abs(d) / (min(P_HALF.x, P_HALF.y) * edge_band / 0.35), 0.0, 1.0);
}

fn radial_bend(q: vec2<f32>, d: f32) -> vec2<f32> {
    let c = q - vec2<f32>(P_BODY_X, 0.0);
    let k = pow(radial_ratio(d), params[23].x) * smoothstep(1.5 * P_CSS_PX, -0.5 * P_CSS_PX, d);
    return -c / max(length(c), 1e-4) * k * params[23].zw;
}

// Frost after the radial bend: every tap is bent on its own, and taps outside the glass are left out.
fn frosted_radial(q: vec2<f32>, dq: f32, sigma: f32) -> vec3<f32> {
    let lod = max(log2(sigma * 0.8 * P_UNIT) - 0.5, 0.0);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 32; i++) {
        let f = f32(i) + 0.5;
        let r = sqrt(f / 32.0) * 2.5 * sigma;
        let a = f * 2.39996323;
        let t = q + r * vec2<f32>(cos(a), sin(a));
        let dt = shape(t);
        let w = exp(-0.5 * r * r / (sigma * sigma)) * step(dt, 0.0);
        sum += backdrop(P_CENTER + t + radial_bend(t, dt), lod) * w;
        total += w;
    }
    if (total > 1e-4) {
        return sum / total;
    }
    return backdrop(P_CENTER + q + radial_bend(q, dq), lod);
}

// What surrounds the glass, at a point of the lens in design units, blurred over `spread`.
// Liquid Glass paints a picture of the page around the glass; here it is the backdrop itself.
fn around(d: vec2<f32>, spread: f32) -> vec3<f32> {
    return backdrop(d, log2(max(spread * P_UNIT, 1.0)));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn saturate_by(c: vec3<f32>, amount: f32) -> vec3<f32> {
    return max(mix(vec3<f32>(luma(c)), c, amount), vec3<f32>(0.0));
}

// The glass, faded with its element (params[40].x is how far: 1 − the element's opacity).
fn fs_backdrop(input: BackdropVarying) -> vec4<f32> {
    return glass_at(input) * (1.0 - clamp(params[40].x, 0.0, 1.0));
}

fn glass_at(input: BackdropVarying) -> vec4<f32> {
    load_params();
    let light_dir = params[12].zw;
    let rim_amount = params[13].x;
    let caustic = params[13].y;
    let inner_amount = params[13].z;
    let top_refl = params[13].w;
    let top_base = params[14].x;
    let rim_width = params[14].y;
    let fresnel_amount = params[14].z;
    let light_mix = params[14].w;
    let shadow_amount = params[15].x;
    let shadow_soft = params[15].y;
    let shadow_offset = params[15].z;
    let shadow_flush = params[15].w;
    let edge_clear = params[16].w;
    let color = params[17].rgb;
    let line_width = params[17].w;
    let line_color = params[18].rgb;
    let border_alpha = params[18].w;
    let outline = params[19];
    let outline_width = params[20].x;
    let refract = params[20].y;
    let mag = params[20].z;
    let disp = params[20].w;
    let blur_center = params[21].x;
    let blur_edge = params[21].y;
    let blur_shift = params[21].z;
    let frost_cover = params[21].w;
    let frost_blur = params[22].x;
    let frost_mix = params[22].y;
    let frost_edge = params[22].z;
    let saturation = params[22].w;
    let bend_curve = params[23].x;
    let edge_band = params[23].y;
    let radial = params[23].zw;
    let bezel = params[24];
    let bezel_shine = params[25].x;
    let glow_blob = params[25].y;
    let glow_halo = params[25].zw;
    let glow_p = params[26];
    let light_p = params[27];
    let mirror_p = params[28];
    let seen_w = params[29];
    let bounce_p = params[30].xy;
    let fall = params[30].z;
    let soft = params[30].w;
    let under_p = params[31].xy;
    let reach = params[31].z;
    let size = frame.size;

    let px = input.local;
    let local = px / P_UNIT - P_CENTER;
    let dist = shape(local);
    // Derivatives must run before fragments can diverge at the shared edge.
    let aa = max(fwidth(dist), 1e-4);
    if (theirs(local)) {
        return vec4<f32>(0.0);
    }
    let ny = local.y / P_HALF.y;
    let nx = (local.x - P_BODY_X) / P_HALF.x;
    let ly = local.y;
    let line_alpha = step(1e-4, line_width) * border_alpha;
    let bevel = P_BEVEL;

    // Drop shadow: tight + ambient, kept near the glass, faded before the edge of the bounds.
    let v_fade = smoothstep(-0.1, 0.9, ny) * 0.92 + 0.08;
    let outside = mix(smoothstep(-4.0, 14.0, dist), 1.0, shadow_flush);
    let near = 1.0 - smoothstep(-6.0, shadow_soft, shape(local - vec2<f32>(0.0, shadow_offset)));
    let far = 1.0 - smoothstep(-10.0, shadow_soft * 1.5, shape(local - vec2<f32>(0.0, shadow_offset * 1.6)));
    let border = min(min(px.x, px.y), min(size.x - px.x, size.y - px.y));
    let sh = clamp((near + far) * shadow_amount * v_fade * outside, 0.0, 0.85) * smoothstep(0.0, 14.0, border);
    var outside_col = vec4<f32>(0.0, 0.0, 0.0, 1.0 - dim(1.0 - sh));

    // Glow: light let in at one point (a press).
    var glow_at = 0.0;
    if (glow_p.w > 0.0) {
        let gd = (local - glow_p.xy) / max(glow_p.z, 1.0);
        glow_at = glow_p.w * exp(-dot(gd, gd));
        if (glow_halo.x > 0.5) {
            var edge_dist = body_rect(local - vec2<f32>(P_BODY_X, 0.0), P_CORNERS);
            if (glow_halo.x > 1.5) {
                edge_dist = round_rect(local - P_BLOB.xy, P_BLOB.zw, P_BLOB_SHAPE.x);
            }
            let halo = glow_at * glow_halo.y * exp(-max(edge_dist, 0.0) / 28.0) * smoothstep(0.0, 14.0, border);
            let page_l = max(luma(P_SURFACE), 1e-4);
            let page_max = max(max(P_SURFACE.r, P_SURFACE.g), P_SURFACE.b);
            let cover = clamp((pow(page_l, 1.0 / (1.0 + halo)) / page_l - 1.0) * page_max / max(1.0 - page_max, 1e-3), 0.0, 1.0);
            outside_col = vec4<f32>(P_SURFACE / max(page_max, 1e-3) * cover, cover + outside_col.a * (1.0 - cover));
        }
    }

    let mask = 1.0 - smoothstep(-aa, aa, dist);
    if (mask <= 0.0) {
        return outside_col;
    }

    // The lighting belongs to the body: a melted blob takes none of it.
    var lit = 1.0;
    if (P_BLOB_SHAPE.y > 0.0) {
        lit = 1.0 - smoothstep(-2.0, 8.0, body_rect(local - vec2<f32>(P_BODY_X, 0.0), P_CORNERS));
    }

    // Surface normal from the bevel's height field.
    let e = 1.25;
    let h = height(local, bevel);
    let grad = vec2<f32>(height(local + vec2<f32>(e, 0.0), bevel) - h, height(local + vec2<f32>(0.0, e), bevel) - h) / e;
    let normal = normalize(vec3<f32>(-grad * 42.0, 1.0));
    let depth = clamp(1.0 - h, 0.0, 1.0);
    let edge = 1.0 - smoothstep(0.0, bevel * edge_band, -dist);
    let dir = normalize(vec2<f32>(shape(local + vec2<f32>(e, 0.0)) - dist, shape(local + vec2<f32>(0.0, e)) - dist) + 1e-6);

    var glass: vec3<f32>;
    if (P_TEXTURED > 0.5 && bezel.x > 0.0) {
        // Bezel bend (Glisse's optics): a point x of the bevel in from the edge shows what lies
        // bend × (1 − √((2 − x) x)) further in, along the way in from the rim.
        let fd = field(local);
        let way = normalize(vec2<f32>(field(local + vec2<f32>(e, 0.0)) - fd, field(local + vec2<f32>(0.0, e)) - fd) + 1e-6);
        let x = clamp(-dist / bezel.x, 0.0, 1.0);
        let pull = bezel.y * (1.0 - sqrt((2.0 - x) * x));
        let middle = P_CENTER + vec2<f32>(P_BODY_X, 0.0);
        let base = middle + (local - vec2<f32>(P_BODY_X, 0.0)) / bezel.z - way * pull;
        let spread = way * pull * bezel.w;
        let split = dot(spread, spread) * P_UNIT * P_UNIT >= 0.04;
        if (frost_blur > 0.0 && dist < 1.0) {
            if (split) {
                glass = vec3<f32>(
                    frosted(base + spread * 0.7778, frost_blur).r,
                    frosted(base, frost_blur).g,
                    frosted(base - spread * 0.7778, frost_blur).b,
                );
            } else {
                glass = frosted(base, frost_blur);
            }
        } else if (split) {
            // Seven readings along the bend, red weighted to the far end and blue to the near.
            let wide = max(log2(max(length(spread) * P_UNIT / 3.0, 1.0)), 0.0);
            let a = backdrop(base + spread, wide);
            let b = backdrop(base + spread * 0.6667, wide);
            let c = backdrop(base + spread * 0.3333, wide);
            let d = backdrop(base, wide);
            let f = backdrop(base - spread * 0.3333, wide);
            let g = backdrop(base - spread * 0.6667, wide);
            let k = backdrop(base - spread, wide);
            glass = vec3<f32>(
                (a.r + b.r * 0.6667 + c.r * 0.3333) * 0.5,
                (b.g * 0.3333 + c.g * 0.6667 + d.g + f.g * 0.6667 + g.g * 0.3333) / 3.0,
                (f.b * 0.3333 + g.b * 0.6667 + k.b) * 0.5,
            );
        } else {
            glass = backdrop(base, 0.0);
        }
        if (saturation != 1.0) {
            glass = saturate_by(glass, saturation);
        }
    } else if (P_TEXTURED > 0.5 && (radial.x > 0.0 || radial.y > 0.0)) {
        // Radial bend, then frost: the card's rim.
        let ratio = radial_ratio(dist);
        let sharp_lod = max(blur_shift, 0.0);
        if (frost_blur > 0.0 && dist < 1.0) {
            let frost = frosted_radial(local, dist, frost_blur * mix(1.0, frost_edge, pow(ratio, 1.3)));
            if (frost_mix < 1.0) {
                glass = mix(bent(P_CENTER + local, radial_bend(local, dist), disp * 0.35, sharp_lod), frost, frost_mix);
            } else {
                glass = frost;
            }
        } else {
            glass = bent(P_CENTER + local, radial_bend(local, dist), disp * 0.35, sharp_lod);
        }
        if (saturation != 1.0) {
            glass = saturate_by(glass, saturation);
        }
    } else if (P_TEXTURED > 0.5) {
        // Refraction: magnify the middle, bend inwards at the rim, split colours slightly.
        var bend_edge = edge;
        var bend_dir = dir;
        if (P_BAND > 0.0) {
            let fd = field(local);
            bend_dir = normalize(vec2<f32>(field(local + vec2<f32>(e, 0.0)) - fd, field(local + vec2<f32>(0.0, e)) - fd) + 1e-6);
            bend_edge = 1.0 - smoothstep(0.0, P_BAND, -fd);
        }
        let magnified = local / (mag * h + 1.0);
        let bend = -bend_dir * refract * pow(bend_edge, bend_curve);
        let split = disp * 0.35;
        let lod = max(mix(blur_center, blur_edge, pow(bend_edge, 1.3)) + blur_shift, 0.0);
        let at = P_CENTER + magnified;
        if (frost_blur > 0.0 && dist < 1.0) {
            let frost = frosted(at + bend, frost_blur * mix(1.0, frost_edge, pow(bend_edge, 1.3)));
            if (frost_mix < 1.0) {
                glass = mix(bent(at, bend, split, lod), frost, frost_mix);
            } else {
                glass = frost;
            }
        } else {
            glass = bent(at, bend, split, lod);
        }
        if (saturation != 1.0) {
            glass = saturate_by(glass, saturation);
        }
    } else {
        // Tinted glass: its own colour in the middle, thinning towards the rim.
        glass = mix(P_SURFACE, color, 1.0 - edge * edge_clear);
    }

    // Top reflection.
    let top = ((1.0 - smoothstep(-0.05, 0.75, ny)) * (1.0 - nx * 0.12) * top_refl * 0.6 + top_base) * lit;
    let top_dim = dim3(vec3<f32>(1.0) - vec3<f32>(1.0, 1.0, 0.72) * top);
    glass *= top_dim;

    // Frosted resting state: the tint over what shows through.
    glass = mix(glass, color, frost_cover * step(0.5, P_TEXTURED));

    // Inner shading: just inside the rim, a wide band on the left, a deep ring.
    let up = clamp(-dir.y, 0.0, 1.0);
    let right = clamp(dir.x, 0.0, 1.0);
    let left = clamp(-dir.x, 0.0, 1.0);
    let down = clamp(dir.y, 0.0, 1.0);
    let inner = inner_amount * lit;
    let inner_band = smoothstep(bevel * -0.19, bevel * -0.024, dist);
    glass *= dim(1.0 - inner_band * (up + left * 0.6 + right * 0.3 + down * 0.15) * inner * 2.2);
    let deep_band = smoothstep(bevel * -0.73, bevel * -0.13, dist);
    glass *= dim(1.0 - deep_band * left * inner * 2.0);
    let hx = (dist + bevel * 0.45) / (bevel * 0.26);
    let ring = exp(-hx * hx);
    glass *= dim(1.0 - ring * (right * 0.9 + up * 0.5 + left * 0.4 + down * 0.3) * inner * 1.5);

    // Rim light and fresnel, leaning a little towards a light that has a direction.
    let fresnel = pow(clamp(1.0 - normal.z, 0.0, 1.0), 6.0);
    let rim_w = max(P_DEVICE_PX * 1.1, 1.0) * rim_width;
    let rim_line = 1.0 - smoothstep(0.0, rim_w * 1.6, abs(dist + rim_w * 1.8));
    let fall_y = exp(-(ly / 30.0) * (ly / 30.0));
    let studio = right * right * fall_y * 0.9 + down * down * 0.2 + left * left * 0.55;
    let light_cos = dot(dir, light_dir);
    let facing = clamp(light_cos, 0.0, 1.0);
    let away = clamp(-light_cos, 0.0, 1.0);
    let aimed = facing * facing * 0.9 + away * away * 0.55;
    let lean = light_mix * 0.4;
    let rim_dir = mix(studio, aimed, lean);
    let front = mix(right, facing, lean);
    let back = mix(left, away, lean);

    // What the rim mirrors: the bevel is a curved mirror that looks out the way the rim faces,
    // shorter with depth. It shows what differs from what the glass lies on.
    let into = clamp(-dist / max(mirror_p.z, 1e-3), 0.0, 1.0);
    let look = reach * (1.0 - into);
    let rim_at = P_CENTER + local - dir * dist;
    let across = vec2<f32>(-dir.y, dir.x) * soft * 0.7;
    let mirrors = mirror_p.x + mirror_p.y > 0.0 && into < 1.0;
    let inside = min(P_HALF.x, P_HALF.y);
    var seen = vec3<f32>(0.0);
    var under = P_SURFACE;
    if (mirrors) {
        under = vec3<f32>(0.0);
        for (var i = 0; i < 3; i++) {
            let ahead = look * (0.4 + 0.3 * f32(i));
            let at = rim_at + dir * ahead;
            let w = seen_w[i];
            seen += (around(at, soft) * 0.4 + around(at + across, soft) * 0.3 + around(at - across, soft) * 0.3) * w;
            let below = rim_at - dir * min(ahead, inside);
            under += (around(below, soft) * 0.4 + around(below + across, soft) * 0.3 + around(below - across, soft) * 0.3) * w;
        }
    }
    let lies = abs(under - P_SURFACE);
    under = mix(P_SURFACE, under, smoothstep(under_p.x, under_p.y, max(max(lies.r, lies.g), lies.b)));
    let seen_max = max(max(seen.r, seen.g), seen.b);
    let bounce = mix(vec3<f32>(1.0), seen / max(seen_max, 1e-3), smoothstep(0.08, 0.5, seen_max) * bounce_p.y);
    var rim_col = mix(vec3<f32>(1.0), bounce, down * 0.6);
    rim_col = mix(rim_col, bounce * bounce_p.x, back * 0.85);
    glass += rim_col * (rim_line * rim_dir * rim_amount + fresnel * front * fresnel_amount * step(0.001, rim_amount)) * lit;

    if (mirrors) {
        let differs = (seen - under) * seen_w.w;
        var much = max(max(abs(differs.r), abs(differs.g)), abs(differs.b));
        let hue = differs / max(much, 1e-4);
        much = min(much, 1.0);
        let band = pow(1.0 - into, fall) * mirror_p.y * smoothstep(0.0, rim_w * 1.8, -dist);
        let mirror = min(lit * max(rim_line * mirror_p.x, band), 1.0) * much;
        glass *= vec3<f32>(1.0) - max(-hue, vec3<f32>(0.0)) * mirror * mirror_p.w;
        glass += max(clamp(under + hue, vec3<f32>(0.0), vec3<f32>(1.0)) - glass, vec3<f32>(0.0)) * mirror;
    }

    // Glow: brightens what is there, keeping its colour (L becomes L^(1 / (1 + amount))).
    let glass_l = max(luma(glass), 1e-4);
    let glow_here = glow_at * mix(glow_blob, 1.0, lit);
    glass *= pow(glass_l, 1.0 / (1.0 + glow_here)) / glass_l;

    // Pointer light: white where a press landed, falling off evenly to its radius.
    var white = 0.0;
    if (light_p.w > 0.0) {
        white = light_p.w * max(1.0 - length(local - light_p.xy) / max(light_p.z, 1e-3), 0.0);
    }
    if (white > 0.0) {
        glass = mix(glass, vec3<f32>(1.0), min(white, 1.0));
    }

    // Caustic: warm light gathering inside the bottom edge.
    glass += vec3<f32>(1.0, 0.92, 0.86) * smoothstep(0.72, 0.98, depth) * down * caustic * lit;

    // Bordered body: a flat line just inside the edge, and an outline on the very edge.
    glass = mix(glass, line_color, smoothstep(-line_width - aa, -line_width + aa, dist) * line_alpha);
    if (outline_width > 0.0) {
        glass = mix(glass, outline.rgb, smoothstep(-outline_width - aa, -outline_width + aa, dist) * outline.a);
    }
    // The light on a bezel's rim: a line brightest at the very edge, gone 1.22 px in.
    if (bezel_shine > 0.0) {
        let to_light = abs(dir.x + dir.y);
        let along = max(-dist, 0.0) / (1.22 * P_CSS_PX * sqrt(max(1.0, to_light)));
        if (along < 1.0) {
            glass = mix(glass, vec3<f32>(1.0), bezel_shine * pow(min(1.0, to_light), 1.5) * (1.0 - pow(along, 1.5)));
        }
    }

    // Both are premultiplied (the shadow is black at alpha `a`), as WebGL's canvas was.
    return mix(outside_col, vec4<f32>(clamp(glass, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0), mask);
}
