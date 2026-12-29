// The far reaches of the Ether Channel. The bridge and the signs write the same depth and colour as any grain.
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }

/// What there is where nothing stands: a little of the ether's own light, deep and without a shape.
const DEEP: vec3f = vec3f(0.016, 0.011, 0.039);
/// How much more of the faint stars there is to see than through the air of a night.
const CLEAR: vec3f = vec3f(2.4, 1.7, 2.0);

@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let way = normalize(ray(at.xy));
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    // The same stars as over the land one has left. No air is before them here, so far more is seen of those that are faint.
    let sky = DEEP + faint(thick(way, bayer_big(px))) * CLEAR + stars(way);
    if (far <= 0.0) { return vec4f(sky / g.out_.y, 0.15); }
    let c = textureLoad(t0, px, 0);
    let n = normal_of(shape);
    let upper = max(n.z, 0.0);
    let rim = max(dot(n, normalize(vec3f(-0.45, 0.52, 0.66))), 0.0);
    let own = glow_of(c.a);
    let color = c.rgb * (vec3f(0.53, 0.66, 0.86) * (0.46 + 0.40 * upper) + vec3f(0.76, 0.60, 0.55) * rim * 0.35 + own * 4.0);
    let k = min(0.8, 1.0 - exp(-max(far - 3.0, 0.0) * 0.021));
    return vec4f(mix(color, sky, k * (1.0 - own * 0.81)) / g.out_.y, 0.20 + 0.80 * own);
}
