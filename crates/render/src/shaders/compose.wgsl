// Colour x light, and what is only dark. t0: colour, t1: shape, t2: light
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
/// The light on a pixel. Where light is coarser than the scene: that of the first of the places round it that is on the same
/// surface and faces the same way, so that nothing shines through an edge.
fn light_on(px: vec2i, far: f32, n: vec3f) -> vec4f {
    let k = i32(g.fine.w);
    let own = px / k; let off = px - own * k;
    if (off.x + off.y == 0) { return textureLoad(t2, own, 0); }
    for (var i = 0; i < 4; i++) {
        let to = vec2i(i & 1, i >> 1u) * off;
        if (i > 0 && to.x + to.y == 0) { continue; }
        let s = textureLoad(t1, (own + to) * k, 0);
        if (abs(far_of(s) - far) < 0.03 + far * 0.03 && dot(normal_of(s), n) > 0.85) { return textureLoad(t2, own + to, 0); }
    }
    return textureLoad(t2, own, 0);
}
/// What a pixel of the scene shows by the light on it, with `dots` to dither its light by.
fn shown(lamps: vec3f, color: vec4f, n: vec3f, away: f32, to_eye: vec3f, dots: f32) -> vec3f {
    let light = rolled(lamps * g.out_.y, 2.8, 2.8);
    // Beyond the lamp: only enough to doubt what you see.
    let faint = g.amb.rgb * (0.6 + 0.4 * n.z + 0.35 * max(dot(n, to_eye), 0.0)) * exp(-away * g.amb.a);
    return color.rgb * (band(light, dots) + faint) + color.rgb * glow_of(color.a) * 2.6;
}
/// What a wet floor shows of the room above it: a short walk along the way out, through the picture itself.
fn mirrored(p: vec3f, way: vec3f, dots: f32) -> vec3f {
    var s = 0.1 + 0.08 * dots;
    for (var k = 0; k < 14; k++) {
        let q = place(p + way * s);
        if (q.w < 0.1) { break; }
        let at = vec2f(q.x / q.w * 0.5 + 0.5, 0.5 - q.y / q.w * 0.5);
        if (at.x < 0.0 || at.x >= 1.0 || at.y >= 1.0) { break; }
        // Over the top of the picture there is more of what is at the top of it.
        let px = vec2i(vec2f(at.x, max(at.y, 0.004)) * g.size.xy);
        if (at.y < 0.0) {
            let above = textureLoad(t1, px, 0);
            return shown(light_at(px).rgb, textureLoad(t0, px, 0), normal_of(above), far_of(above), -way, dots) * 0.7;
        }
        let shape = textureLoad(t1, px, 0);
        let far = far_of(shape);
        if (far > 0.0 && q.w > far + 0.02 && q.w < far + 0.12 + s * 0.45) {
            let n = normal_of(shape);
            return shown(light_at(px).rgb, textureLoad(t0, px, 0), n, far, -way, dots);
        }
        s *= 1.33;
    }
    return g.amb.rgb * 0.12;
}
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let color = textureLoad(t0, px, 0);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    if (far <= 0.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let n = normal_of(shape);
    let p = g.eye.xyz + ray(at.xy) * far;
    let away = distance(p, g.eye.xyz);
    // The dither belongs to the texels. Where those are smaller than pixels it would only crawl, so it stops.
    let dots = mix(bayer3(texel_of(p, n)), 0.5, smoothstep(7.0, 10.0, away));
    let to_eye = normalize(g.eye.xyz - p);
    let lamps = light_on(px, far, n);
    var lit = shown(lamps.rgb, color, n, away, to_eye, dots);
    if (g.wet.x > 0.5) {
        // The inspector's lens: its own colours, flat but for the way they face, and the rest of the world almost out.
        if (glow_of(color.a) > 0.97) { return vec4f(color.rgb * (0.6 + 0.4 * max(dot(n, to_eye), 0.0)) / g.out_.y, 1.0); }
        return vec4f(vec3f(luma(lit)) * 0.16 / g.out_.y, 1.0);
    }
    let gloss = gloss_of(color.a);
    if (n.z > 0.9 && gloss > 0.25 && gloss < 0.97) {
        // A pool shines whatever its colour: with the flames that glance off it, and at a slant with the room.
        let light = lamps * g.out_.y;
        let slant = 1.0 - max(dot(n, to_eye), 0.0);
        let glint = light.rgb / max(luma(light.rgb), 0.001) * light.a;
        lit += (floor(glint * 6.0 + dots) / 6.0) * 0.55 * gloss + mirrored(p, reflect(-to_eye, n), dots) * gloss * (0.12 + 0.68 * slant * slant * slant);
    }
    // The air itself takes a little of everything with distance.
    let air = 1.0 - exp(-away * 0.018);
    var c = mix(lit, g.amb.rgb * 0.05, air);
    // The lantern's beam hangs in the dust: a soft cone, streaked where the dust is thicker.
    let way = normalize(ray(at.xy));
    let cone = beam(way) * g.hand_color[0].a;
    let end = min(away, 11.0);
    // Too faint for the first of the steps it is drawn in: nothing.
    if (cone > 0.01 && end * 0.1 * cone * g.hand_color[1].a * 64.0 + bayer(px) >= 1.0) {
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
