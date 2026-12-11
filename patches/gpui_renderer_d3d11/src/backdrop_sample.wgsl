    let uv = device / frame.viewport_size;
    let level = clamp(lod, 0.0, frame.mip_count - 1.0);
    var samples: array<vec4<f32>, 2>;
    for (var i = 0u; i < 2u; i++) {
        let mip = min(i32(level) + i32(i), i32(frame.mip_count) - 1);
        let extent = vec2<i32>(textureDimensions(backdrop_texture, mip));
        let p = uv * vec2<f32>(extent) - vec2<f32>(0.5);
        let origin = vec2<i32>(floor(p));
        let weight = fract(p);
        let low = vec2<i32>(0);
        let high = extent - vec2<i32>(1);
        let a = textureLoad(backdrop_texture, clamp(origin, low, high), mip);
        let b = textureLoad(backdrop_texture, clamp(origin + vec2<i32>(1, 0), low, high), mip);
        let c = textureLoad(backdrop_texture, clamp(origin + vec2<i32>(0, 1), low, high), mip);
        let d = textureLoad(backdrop_texture, clamp(origin + vec2<i32>(1, 1), low, high), mip);
        samples[i] = mix(mix(a, b, weight.x), mix(c, d, weight.x), weight.y);
    }
    return mix(samples[0], samples[1], fract(level));
