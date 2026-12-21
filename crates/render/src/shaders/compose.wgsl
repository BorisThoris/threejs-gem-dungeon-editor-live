// Colour x light, and what is only dark. t0: colour, t1: shape, t2: light
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let color = textureLoad(t0, px, 0);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    if (far <= 0.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let light = textureLoad(t2, px, 0).rgb * g.out_.y;
    let n = normal_of(shape);
    let p = g.eye.xyz + ray(at.xy) * far;
    let away = distance(p, g.eye.xyz);
    // The dither belongs to the texels. Where those are smaller than pixels it would only crawl, so it stops.
    let dots = mix(bayer3(texel_of(p, n)), 0.5, smoothstep(7.0, 10.0, away));
    // Beyond the lamp: only enough to doubt what you see.
    let faint = g.amb.rgb * (0.6 + 0.4 * n.z + 0.35 * max(dot(n, normalize(g.eye.xyz - p)), 0.0)) * exp(-away * g.amb.a);
    let lit = color.rgb * (band(light, dots) + faint) + color.rgb * glow_of(color.a) * 2.6;
    // The air itself takes a little of everything with distance.
    let air = 1.0 - exp(-away * 0.018);
    var c = mix(lit, g.amb.rgb * 0.05, air);
    // The lantern's beam hangs in the dust: a soft cone, streaked where the dust is thicker.
    let way = normalize(ray(at.xy));
    let cone = beam(way) * g.hand_color[0].a;
    if (cone > 0.01) {
        let end = min(away, 11.0);
        var dust = 0.0;
        for (var k = 0; k < 5; k++) {
            let s = (f32(k) + bayer(px)) / 5.0;
            let q = g.eye.xyz + way * end * s;
            let thick = noise(q.xy * 0.9 + vec2f(q.z * 1.3 + g.eye.w * 0.11, g.eye.w * 0.07)) * noise(q.xy * 3.1 - vec2f(g.eye.w * 0.2, q.z * 2.7));
            dust += thick * (1.0 - s * end / 12.0) * smoothstep(0.3, 1.5, s * end);
        }
        let glow = dust / 5.0 * end * 0.1 * cone * g.hand_color[1].a;
        c += vec3f(1.0, 0.6, 0.27) * (floor(glow * 64.0 + bayer(px)) / 64.0) * 0.4;
    }
    return vec4f(c / g.out_.y, 1.0);
}
