// The far reaches of the Ether Channel. The bridge and the signs write the same depth and colour as any grain.
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }

fn firmament(way: vec3f, px: vec2i) -> vec3f {
    let theta = atan2(way.x, -way.y);
    let height = way.z;
    let haze = exp(-abs(height + 0.12) * 2.8);
    let fold = height + 0.09 * cos(theta * 2.0) + 0.12 * sin(theta - 0.38);
    let dust = noise(way.xy * 5.5 + way.yz * 4.0);
    let veil = noise(way.xz * 18.0 + way.zy * 8.0) * 0.38 + dust * 0.62;
    let soft = exp(-abs(fold - 0.14 - 0.13 * dust) * 5.1) * smoothstep(0.23, 0.74, veil);
    let blue = exp(-abs(height + 0.31 + 0.18 * cos(theta * 2.0 + 1.1)) * 5.0) * (0.25 + 0.75 * dust);
    var c = vec3f(0.016, 0.011, 0.039) + haze * vec3f(0.028, 0.026, 0.071) + blue * vec3f(0.018, 0.063, 0.086);
    c += stepped(soft, 9.0, bayer(px)) * mix(vec3f(0.080, 0.046, 0.204), vec3f(0.182, 0.070, 0.127), dust);

    // Two reticles in the deep keep their place as the eye moves along the bridge.
    let pole = normalize(vec3f(0.13, -1.0, 0.23));
    let at = distance(way, pole);
    let mist = exp(-at * 8.0) * (0.55 + 0.45 * veil);
    let ring = 1.0 - smoothstep(0.0015, 0.012, abs(at - 0.105));
    let outer = 1.0 - smoothstep(0.0007, 0.005, abs(at - 0.141));
    c += mist * vec3f(0.27, 0.102, 0.092) + (ring * 0.33 + outer * 0.060) * vec3f(1.0, 0.53, 0.24);
    c = mix(c, vec3f(0.018, 0.015, 0.041), (1.0 - smoothstep(0.081, 0.096, at)) * 0.85);

    let lat = asin(clamp(height, -1.0, 1.0));
    let field = vec2f(theta / TAU * 296.0, lat * 56.0);
    let cell = floor(field);
    let here = fract(field) - vec2f(hash(cell + 17.0), hash(cell + 91.0)) * 0.60 - 0.20;
    let chance = hash(cell);
    let bright = smoothstep(0.944, 1.0, chance);
    let spot = 1.0 - smoothstep(0.035, 0.095 + 0.085 * bright, length(here));
    let tint_ = mix(vec3f(0.57, 0.77, 1.0), vec3f(1.0, 0.70, 0.37), hash(cell + 32.0));
    c += tint_ * spot * bright * bright * (0.40 + 0.95 * soft);
    return c;
}

@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let way = normalize(ray(at.xy));
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    let sky = firmament(way, px);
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
