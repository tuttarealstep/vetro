// The wave a page turns behind (Sweep): Distortion Waves 0.1.0 by Jakub Antalik
// (libraries.dev/waves, MIT), `renderer.ts`, as Liquid Glass UI takes it whole in
// `glass-wave-renderer.ts` (MIT), one screen on both sides of the front ("same"). The lens that
// swells the page along the front and splits its colours, the progressive blur, the colour on
// the front, on the edges of the window and the hairline are his, number for number. What is
// different: the screen is the window itself, read live (the backdrop), and its blurred copies
// are taps of the backdrop's mip chain instead of textures blurred ahead of time. The particles
// are quads drawn after this.
//
// MIT License. Copyright (c) 2026 Jakub Antalik. The full notice is in vetro-core's wave.rs.
//
// Lengths are in the wave's points (a point is `to_pt` device px wide): see `params` below.
// params[0]: ox, oy, spine, radius        params[1]: squash, time, energy, swell
// params[2]: gravity, glow, clear radius, rim   params[3]: tilt, ring, hold, hair clear radius
// params[4]: width, height (pt), device px per pt, lens (0/1)
// params[5]: amplitude, lens width, aberration, blur   params[6]: blur ahead, blur behind, near, colours
// params[7]: lead, tail, strength, rim width   params[8]: rim softness, corner, uneven, pulse
// params[9]: hairline width, opacity, white, flip x   params[10]: ahead (oklab), flip y
// params[11]: behind (oklab), how much of it shows (fades the whole wave)
// params[12]: what stays in front (centre and half size, device px; no size: nothing)   params[13].x its radius
// params[14..23]: the palette (oklab)   params[23..30]: the lumps (centre, length, depth)

const PI: f32 = 3.14159265;
const COVER_ZONE: f32 = 60.0;
const LUMPS: i32 = 7;

struct Field {
    d: f32,
    n: vec2<f32>,
    q: vec2<f32>,
    raw: vec2<f32>,
    g: f32,
}

fn px_per_pt() -> f32 {
    return params[4].z;
}

fn flip(p: vec2<f32>) -> vec2<f32> {
    let size = params[4].xy;
    return vec2<f32>(select(p.x, size.x - p.x, params[9].w > 0.5), select(p.y, size.y - p.y, params[10].w > 0.5));
}

fn held_at(p: vec2<f32>) -> f32 {
    let hold = params[3].z;
    if (hold <= 0.0) {
        return 1.0;
    }
    return smoothstep(hold * 0.9, hold * 1.8, length(p - params[0].xy));
}

fn field_at(p: vec2<f32>) -> Field {
    let raw = p - params[0].xy;
    let tilt = params[3].x;
    let cs = cos(tilt);
    let sn = sin(tilt);
    let q = vec2<f32>(cs * raw.x + sn * raw.y, -sn * raw.x + cs * raw.y);
    let spine = params[0].z;
    let radius = params[0].w;
    let squash = params[1].x;
    let time = params[1].y;
    let swell = params[1].w;
    let mx = q.x * squash;
    let v = vec2<f32>(max(abs(mx) - spine, 0.0), q.y);
    let l = max(length(v), 1e-3);
    let grad = vec2<f32>(v.x * sign(q.x) * squash, v.y) / l;
    let g = max(length(grad), 1e-3);
    var bend: f32;
    if (params[3].y > 0.5) {
        let a = atan2(q.y, q.x);
        bend = 0.62 * sin(2.0 * a + time * 1.1) + 0.38 * sin(3.0 * a - time * 1.5 + 1.7);
    } else {
        let s = mx * 0.0058;
        bend = 0.62 * sin(s + time * 1.1) + 0.38 * sin(s * 2.1 - time * 1.5 + 1.7);
    }
    let n = grad / g;
    var o: Field;
    o.d = (l - radius) / g + swell * bend;
    o.n = vec2<f32>(cs * n.x - sn * n.y, sn * n.x + cs * n.y);
    o.q = q;
    o.raw = raw;
    o.g = g;
    return o;
}

// The page at a point of the wave's (mirrored) screen, in points, under a blur of `sigma` points:
// a single read when sharp, else taps on a golden-angle spiral, each from a mip about as wide as
// the gap between them.
fn screen(s: vec2<f32>, sigma: f32) -> vec3<f32> {
    let size = params[4].xy;
    let k = px_per_pt();
    if (sigma < 0.35) {
        let at = clamp(s, vec2<f32>(0.5), size - 0.5);
        return backdrop_sample(frame.origin + flip(at) * k, 0.0).rgb;
    }
    let lod = max(log2(sigma * k * 0.9) - 0.5, 0.0);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 12; i++) {
        let f = f32(i) + 0.5;
        let r = sqrt(f / 12.0) * 2.2 * sigma;
        let a = f * 2.39996323;
        let w = exp(-0.5 * r * r / (sigma * sigma));
        let at = clamp(s + r * vec2<f32>(cos(a), sin(a)), vec2<f32>(0.5), size - 0.5);
        sum += backdrop_sample(frame.origin + flip(at) * k, lod).rgb * w;
        total += w;
    }
    return sum / total;
}

fn lensed(s: vec2<f32>, split: vec2<f32>, sigma: f32) -> vec3<f32> {
    if (dot(split, split) < 0.0625) {
        return screen(s, sigma);
    }
    let spectrum = array<vec3<f32>, 5>(
        vec3<f32>(0.571, 0.0, 0.0), vec3<f32>(0.343, 0.206, 0.0), vec3<f32>(0.086, 0.588, 0.086), vec3<f32>(0.0, 0.206, 0.343), vec3<f32>(0.0, 0.0, 0.571)
    );
    var o = vec3<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let along = f32(i) / 4.0 * 2.0 - 1.0;
        o += screen(s + split * along, sigma) * spectrum[i];
    }
    return o;
}

// The window's edge, with the circular corners CSS draws.
fn edge_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - (half_size - r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn perimeter_at(p: vec2<f32>, half_size: vec2<f32>, r: f32) -> vec2<f32> {
    let ex = max(half_size.x - r, 0.0);
    let ey = max(half_size.y - r, 0.0);
    let arc = 0.5 * PI * r;
    let per = 4.0 * (ex + ey + arc);
    let ax = abs(p.x);
    let ay = abs(p.y);
    if (ax > ex && ay > ey) {
        let v = p - vec2<f32>(sign(p.x) * ex, sign(p.y) * ey);
        var a: f32;
        var base: f32;
        if (p.x >= 0.0 && p.y < 0.0) {
            a = atan2(v.x, -v.y);
            base = ex;
        } else if (p.x >= 0.0) {
            a = atan2(v.y, v.x);
            base = ex + arc + 2.0 * ey;
        } else if (p.y >= 0.0) {
            a = atan2(-v.x, v.y);
            base = 3.0 * ex + 2.0 * arc + 2.0 * ey;
        } else {
            a = atan2(-v.y, -v.x);
            base = 3.0 * ex + 3.0 * arc + 4.0 * ey;
        }
        return vec2<f32>(base + r * clamp(a, 0.0, 0.5 * PI), per);
    }
    var side_hit = (half_size.x - ax) < (half_size.y - ay);
    if (ax > ex) {
        side_hit = true;
    } else if (ay > ey) {
        side_hit = false;
    }
    if (side_hit) {
        return vec2<f32>(select(3.0 * ex + 3.0 * arc + 2.0 * ey + (ey - p.y), ex + arc + (p.y + ey), p.x >= 0.0), per);
    }
    return vec2<f32>(select(ex + 2.0 * arc + 2.0 * ey + (ex - p.x), select(per + p.x, p.x, p.x >= 0.0), p.y < 0.0), per);
}

fn rim_thickness(s: f32, per: f32) -> f32 {
    var t = 0.08;
    for (var i = 0; i < LUMPS; i++) {
        let lump = params[23 + i];
        var ds = s - lump.x;
        ds -= per * floor(ds / per + 0.5);
        let k = ds / lump.y;
        t += lump.z * exp(-k * k);
    }
    return t / 1.0498;
}

fn dither(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
}

fn palette_at(u: f32) -> vec3<f32> {
    let count = i32(params[6].w);
    let x = fract(u) * f32(count);
    let i = min(i32(x), count - 1);
    let j = select(i + 1, 0, i + 1 == count);
    var m = fract(x);
    m = m * m * (3.0 - 2.0 * m);
    return mix(params[14 + i].rgb, params[14 + j].rgb, m);
}

fn oklab_to_srgb(c: vec3<f32>) -> vec3<f32> {
    var l = c.x + 0.3963377774 * c.y + 0.2158037573 * c.z;
    var m = c.x - 0.1055613458 * c.y - 0.0638541728 * c.z;
    var s = c.x - 0.0894841775 * c.y - 1.2914855480 * c.z;
    l = l * l * l;
    m = m * m * m;
    s = s * s * s;
    let lin = clamp(
        vec3<f32>(
            4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
        ),
        vec3<f32>(0.0),
        vec3<f32>(1.0)
    );
    return mix(12.92 * lin, 1.055 * pow(lin, vec3<f32>(1.0 / 2.4)) - 0.055, step(vec3<f32>(0.0031308), lin));
}

fn fs_backdrop(input: BackdropVarying) -> vec4<f32> {
    // What the ring came out from under stays in front of it, as it is.
    let keep = params[12];
    if (keep.z > 0.0) {
        let r = params[13].x;
        let kq = abs(input.local - keep.xy) - keep.zw + r;
        if (length(max(kq, vec2<f32>(0.0))) + min(max(kq.x, kq.y), 0.0) - r < 0.0) {
            return vec4<f32>(0.0);
        }
    }
    let size = params[4].xy;
    let p = flip(input.local / px_per_pt());
    let shown = params[11].w;

    let w = field_at(p);
    let energy = params[1].z;
    let gravity = params[2].x;
    let held = held_at(p);

    // ─── The screen, through the swell (waveLens) ───
    var s = p;
    var split = vec2<f32>(0.0);
    if (params[4].w > 0.5) {
        let amplitude = params[5].x;
        let lens_width = params[5].y;
        let u = w.d / (lens_width * select(1.5, 0.85, w.d > 0.0));
        let lift = exp(-u * u);
        let r = max(length(w.raw), 1.0);
        let swollen = w.n * energy * amplitude * lift * held;
        let inward = w.raw / r;
        s = p - swollen + inward * gravity * exp(-r / 900.0) * held;
        split = (swollen - inward * gravity * exp(-r / 240.0) * held) * params[5].z;
    }
    // The progressive blur, read where the pixel is (waveBlurMask).
    let bu = w.d / select(params[6].y, params[6].x, w.d > 0.0);
    let radius = energy * params[5].w * exp(-bu * bu) * held;

    // Only what the wave changes is drawn: where the lens moves, splits or blurs the page.
    let moved = max(smoothstep(0.03, 0.4, length(s - p)), smoothstep(0.03, 0.4, length(split)));
    let own = max(moved, smoothstep(0.0, 0.6, radius)) * shown;
    var col = vec3<f32>(0.0);
    if (own > 0.0) {
        col = lensed(s, split, radius);
    }

    // ─── The colour (waveBand) ───
    let d = w.d;
    let time = params[1].y;
    let glow = params[2].y;
    let rim = params[2].w;
    let rim_width = params[7].w;
    let hair_w = params[9].x;
    let uneven = params[8].z;
    let corner = params[8].y;
    let c = p - size * 0.5;
    let inset = max(-edge_sdf(c, size * 0.5, corner), 0.0);
    let near_edge = rim > 0.0 && inset < max(rim_width * 2.2 * (1.0 + 1.9 * uneven), hair_w * 0.5 + 0.75);
    let fc = input.position.xy;
    if (glow <= 0.0 && !near_edge) {
        return vec4<f32>((col + dither(fc) / 255.0) * own, own);
    }
    let lead = params[7].x;
    let tail = params[7].y;
    let strength = params[7].z;
    let rim_softness = params[8].x;
    let pulse = params[8].w;
    let ring = params[3].y > 0.5;
    let turn = atan2(w.q.y, w.q.x);
    let along = w.q.x * 0.0068;
    var lobes: f32;
    if (ring) {
        lobes = 0.5 + 0.5 * sin(2.0 * turn + time * 1.4) * cos(turn - time * 0.7 + 1.2);
    } else {
        lobes = 0.5 + 0.5 * sin(along * 1.3 + time * 1.4) * cos(along * 0.6 - time * 0.7 + 1.2);
    }
    var band_a = 0.0;
    if (glow > 0.0 && d < lead) {
        if (d >= 0.0) {
            let k = 1.0 - d / lead;
            band_a = k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
        } else {
            band_a = pow(1.0 - clamp(-d / (tail * mix(0.6, 1.3, lobes)), 0.0, 1.0), 2.3);
        }
        band_a *= glow * strength * mix(0.6, 1.0, exp(-inset / 140.0)) * held;
    }
    let around_a = atan2(c.y / size.y, c.x / size.x);
    var rim_a = 0.0;
    var hair_a = 0.0;
    var shimmer = 0.5;
    if (near_edge) {
        let edge = perimeter_at(c, size * 0.5, corner);
        var thickness = 1.0;
        if (uneven > 0.0) {
            thickness = max(1.0 + (rim_thickness(edge.x, edge.y) - 1.0) * uneven, 0.04);
        }
        let hk = inset / (rim_width * thickness);
        let hug = exp(-hk * hk);
        let reached = 1.0 - smoothstep(-lead * 0.7, lead * 0.5, d);
        let kept = smoothstep(-rim_softness, rim_softness, d + (params[0].w - params[2].z) / w.g);
        shimmer = 0.5 + 0.5 * sin(time * 3.4 - edge.x / edge.y * 4.0 * PI);
        rim_a = hug * reached * kept * rim * mix(1.0, 0.7 + 0.3 * shimmer, pulse);
        if (hair_w > 0.0) {
            let line = 1.0 - smoothstep(hair_w * 0.5, hair_w * 0.5 + 0.75, inset);
            let hair_kept = smoothstep(-rim_softness, rim_softness, d + (params[0].w - params[3].w) / w.g);
            hair_a = line * reached * hair_kept * rim * params[9].y * mix(0.5, 1.0, smoothstep(0.1, 1.5, thickness))
                * mix(1.0, 0.55 + 0.45 * shimmer, pulse);
        }
    }
    let a = 1.0 - (1.0 - band_a) * (1.0 - rim_a);
    let total = 1.0 - (1.0 - a) * (1.0 - hair_a);
    if (total <= 0.0005) {
        return vec4<f32>((col + dither(fc) / 255.0) * own, own);
    }
    var flow = 0.62 + time * 0.13 + d * 0.0015;
    if (ring) {
        flow += turn / (2.0 * PI);
    } else {
        flow += along * 0.2 + 0.05 * sin(w.q.y * 0.009 + time);
    }
    var lab = palette_at(flow);
    lab = mix(lab, params[10].rgb, 0.5 * exp(-pow(abs((d - 30.0) / 50.0), 2.0)));
    lab = mix(lab, params[11].rgb, 0.5 * exp(-pow(abs((d + 84.0) / 72.0), 2.0)));
    lab = vec3<f32>(lab.x, lab.yz * 1.22);
    lab = mix(lab, vec3<f32>(0.99, 0.0, 0.0), 0.7 * exp(-pow(abs((d + 8.0) / 26.0), 2.0)));
    var rim_lab = palette_at(around_a / (2.0 * PI) + time * (0.12 + 0.25 * pulse) + inset * 0.0012);
    rim_lab = vec3<f32>(rim_lab.x, rim_lab.yz * 1.1);
    lab = mix(lab, rim_lab, rim_a / (rim_a + band_a + 1e-4));
    var rgb = oklab_to_srgb(lab);
    if (hair_a > 0.0) {
        let hair = mix(oklab_to_srgb(rim_lab), vec3<f32>(1.0), params[9].z * (0.5 + 0.5 * shimmer));
        rgb = (rgb * a * (1.0 - hair_a) + hair * hair_a) / total;
    }
    let noise = dither(fc) * 2.0 / 255.0;
    // The colour over the page, premultiplied, so it lies as well where the wave leaves the page alone.
    let over = clamp(total + noise, 0.0, 1.0) * shown;
    return vec4<f32>(col * own * (1.0 - over) + clamp(rgb + noise, vec3<f32>(0.0), vec3<f32>(1.0)) * over, 1.0 - (1.0 - own) * (1.0 - over));
}
