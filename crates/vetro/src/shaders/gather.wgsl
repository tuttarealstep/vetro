// The gather: the page leans in towards a point, lets go, and a ripple runs out of it. Ported
// from Liquid Glass UI's `glass-gather.ts` (MIT), itself from GlimmScope, the page effect of
// glimm (glimm.dev, MIT, Noman Ijaz), with its numbers. Here the page is the window beneath,
// read live from the backdrop: no picture of it is taken.
//
// All lengths in CSS px; the bounds are the whole field.
// params[0]: dpr, the point (x, y, from the bounds' top left), span
// params[1]: reach, scale, gather, haze
// params[2]: front, width, ring, split
// params[3]: lean pull, lean falloff (share of the span)
// params[4]: wave: haze, crest, trough, wake
// params[5]: what is left as it is, live (its centre and half size; no size: nothing), params[6].x its corner radius

fn page_at(p: vec2<f32>, lod: f32) -> vec4<f32> {
    let dpr = params[0].x;
    let size = frame.size / dpr;
    return backdrop_sample(frame.origin + clamp(p, vec2<f32>(0.0), size) * dpr, lod);
}

fn soft(p: vec2<f32>, r: f32) -> vec4<f32> {
    if (r < 0.4) {
        return page_at(p, 0.0);
    }
    let lod = max(0.0, log2(r * params[0].x / 5.0));
    var acc = page_at(p, lod);
    for (var i = 1; i < 16; i = i + 1) {
        let fi = f32(i);
        let a = fi * 2.39996;
        acc += page_at(p + vec2<f32>(cos(a), sin(a)) * sqrt(fi / 16.0) * r, lod);
    }
    return acc / 16.0;
}

fn fs_backdrop(input: BackdropVarying) -> vec4<f32> {
    let dpr = params[0].x;
    let o = params[0].yz;
    let span = params[0].w;
    let reach = params[1].x;
    let scale = params[1].y;
    let gather = params[1].z;
    let haze = params[1].w;
    let front = params[2].x;
    let width = params[2].y;
    let ring = params[2].z;
    let split_k = params[2].w;
    let lean = params[3].xy;
    let wave = params[4];

    let px = input.local / dpr;
    let d = px - o;
    let dist = length(d);
    var dir = vec2<f32>(0.0);
    if (dist > 0.001) {
        dir = d / dist;
    }
    // The field ends where nothing is moved any more: past it the page itself shows.
    let within = 1.0 - smoothstep(0.6 * reach, reach, dist);

    // Gather: read further out near the point, so the page there is drawn in towards it, with a
    // ring of softening around it.
    let near = exp(-dist / (lean.y * span));
    var mv = d * gather * lean.x * near;
    var blur = haze * wave.x * scale * near * near * smoothstep(48.0, 48.0 + 0.22 * span, dist);

    // The crest pushes the page on as it passes and a weaker trough behind it pulls it back.
    let u = (dist - front) / width;
    let crest = exp(-u * u);
    let trough = exp(-pow((u + 2.6) / 1.4, 2.0));
    mv -= dir * (crest * wave.y - trough * wave.z) * ring * scale;
    blur += wave.w * scale * ring * exp(-pow((u * 0.5 + 0.2) / 0.9, 2.0));

    mv *= within;
    blur *= within;

    // It shows only where it moves the page.
    var shown = smoothstep(0.2, 1.2, length(mv) + blur);
    // What was pressed is left as it is: the page leans in around it.
    let keep = params[5];
    if (keep.z > 0.0) {
        let r = params[6].x;
        let q = abs(px - keep.xy) - keep.zw + r;
        shown *= smoothstep(-0.5, 0.5, length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r);
    }
    if (shown <= 0.0) {
        return vec4<f32>(0.0);
    }
    let sp = px + mv;
    var col = soft(sp, blur);
    // A hairline of colour either side of the crest.
    let split = crest * ring * split_k * scale * within;
    if (split > 0.3) {
        let lod = max(0.0, log2(blur * dpr / 5.0));
        col.r = page_at(sp + dir * split, lod).r;
        col.b = page_at(sp - dir * split, lod).b;
    }
    return vec4<f32>(col.rgb * shown, shown);
}
