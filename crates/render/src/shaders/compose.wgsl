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
fn shown(lamps: vec3f, p: vec3f, color: vec4f, n: vec3f, away: f32, to_eye: vec3f, dots: f32) -> vec3f {
    let light = rolled(lamps * g.out_.y, 2.8, 2.8);
    // Beyond the lamp: only enough to doubt what you see.
    var faint = g.amb.rgb * (0.6 + 0.4 * n.z + 0.35 * max(dot(n, to_eye), 0.0)) * exp(-away * g.amb.a);
    var lamp = 1.0;
    if (g.sun.w > 0.5) {
        let at = (vec3f(texel_of(p, n)) + 0.5) / PPU + n * 0.06;
        let sky = opened(at);
        // By day an eye sees little of a lantern.
        lamp = 1.0 - 0.8 * sky * min(luma(g.fill.rgb) * 1.6, 1.0);
        faint = mix(faint, g.fill.rgb * (0.62 + 0.38 * n.z), sky);
        let square = dot(n, g.sun.xyz);
        if (square > 0.0 && g.sunlight.r > 0.004) {
            var falls = 1.0;
            // The shadows of clouds go over the land.
            if (g.sunlight.w > 0.02) { falls = 1.0 - 0.65 * smoothstep(0.62 - 0.3 * g.sunlight.w, 0.74 - 0.3 * g.sunlight.w, noise(at.xy * 0.045 - vec2f(g.horizon.w * 0.02, g.horizon.w * 0.007))); }
            faint += g.sunlight.rgb * square * falls * sunlit(at, g.sun.xyz);
        }
    }
    return color.rgb * (band(light * lamp, dots) + faint) + color.rgb * glow_of(color.a) * 2.6;
}
/// The least there is to see by, whatever has gone out. Every grain holds a little ether, and that glimmers in the grain's own
/// colour, too faintly for any but an eye that has no other light. No rule counts it, and nobody is found by it.
const LEAST: f32 = 0.030;
/// So far off, in tiles, all of it is seen; and by there no more than a trace, for the big shapes.
const LEAST_NEAR: f32 = 2.0;
const LEAST_FAR: f32 = 11.0;
const LEAST_TRACE: f32 = 0.12;
/// What smoke, steam and the like leave of it, close by and further off.
const LEAST_THICK: vec2f = vec2f(0.95, 0.35);
/// How much of the sky over a surface other surfaces take, from 0 to 1: four looks round it, a third of a tile off.
fn cornered(px: vec2i, p: vec3f, n: vec3f, away: f32) -> f32 {
    let far = clamp(0.3 / away / g.up.w * 0.5 * g.size.y, 3.0, 90.0);
    var shut = 0.0;
    for (var k = 0; k < 4; k++) {
        let off = vec2f(f32(k & 1) * 2.0 - 1.0, f32(k / 2) * 2.0 - 1.0) * far * (0.5 + 0.17 * f32(k));
        let q = clamp(px + vec2i(off), vec2i(0), vec2i(g.size.xy) - 1);
        let to = g.eye.xyz + ray(vec2f(q) + 0.5) * far_of(textureLoad(t1, q, 0)) - p;
        let d = length(to);
        shut += clamp(dot(to, n) / max(d, 0.02) - 0.1, 0.0, 1.0) * smoothstep(1.0, 0.3, d);
    }
    return min(shut * 0.5, 1.0);
}
fn least(c: vec3f, color: vec3f, px: vec2i, p: vec3f, n: vec3f, to_eye: vec3f, away: f32, thick: f32, dots: f32) -> vec3f {
    // The way a surface faces is what tells a wall from a floor and a step from its edge; what faces down has least.
    let shape = 0.22 + 0.42 * max(n.z, 0.0) + 0.42 * max(dot(n, to_eye), 0.0) + 0.1 * min(n.z, 0.0);
    let pale = 0.25 + 2.4 * pow(max(luma(color), 0.0), 0.7);
    let far = mix(1.0, LEAST_TRACE, smoothstep(LEAST_NEAR, LEAST_FAR, away));
    let veil = 1.0 - thick * (1.0 - mix(LEAST_THICK.x, LEAST_THICK.y, smoothstep(3.0, 7.0, away)));
    var want = LEAST * shape * pale * far * veil * (0.92 + 0.16 * dots);
    // Only what is darker than that is raised, and only up to it: where there is light nothing changes.
    if (luma(c) >= want) { return c; }
    want *= 1.0 - 0.6 * cornered(px, p, n, away);
    let hue = mix(vec3f(0.85, 1.0, 1.2), color / max(luma(color), 0.002), 0.8);
    return c + hue * max(want - luma(c), 0.0);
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
            return shown(light_at(px).rgb, p, textureLoad(t0, px, 0), normal_of(above), far_of(above), -way, dots) * 0.7;
        }
        let shape = textureLoad(t1, px, 0);
        let far = far_of(shape);
        if (far > 0.0 && q.w > far + 0.02 && q.w < far + 0.12 + s * 0.45) {
            let n = normal_of(shape);
            return shown(light_at(px).rgb, p + way * s, textureLoad(t0, px, 0), n, far, -way, dots);
        }
        s *= 1.33;
    }
    if (g.sun.w > 0.5) { return heavens(way, dots) * opened(p) * 0.8; }
    return g.amb.rgb * 0.12;
}
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let color = textureLoad(t0, px, 0);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    if (far <= 0.0 && g.sun.w > 0.5) {
        let out_way = normalize(ray(at.xy));
        let c = beyond(g.eye.xyz, out_way, bayer(px));
        if (g.wet.x > 0.5) { return vec4f(vec3f(luma(c)) * 0.16 / g.out_.y, 1.0); }
        return vec4f(weather(c, px, g.eye.xyz + out_way * 200.0, vec3f(0.0), out_way, 200.0) / g.out_.y, 1.0);
    }
    if (far <= 0.0) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let n = normal_of(shape);
    let p = g.eye.xyz + ray(at.xy) * far;
    let away = distance(p, g.eye.xyz);
    // The dither belongs to the texels. Where those are smaller than pixels it would only crawl, so it stops.
    let dots = mix(bayer3(texel_of(p, n)), 0.5, smoothstep(7.0, 10.0, away));
    let to_eye = normalize(g.eye.xyz - p);
    let lamps = light_on(px, far, n);
    var lit = shown(lamps.rgb, p, color, n, away, to_eye, dots);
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
    if (g.sun.w > 0.5) {
        let way = -to_eye; let sky = opened(p + vec3f(0.0, 0.0, 0.1));
        if (gloss > 0.97 && n.z > 0.6) {
            // Standing water has the sky in it, more the flatter one looks.
            let slant = 1.0 - max(dot(n, to_eye), 0.0);
            let up = reflect(way, n);
            let back = mirrored(p, vec3f(up.xy, abs(up.z)), dots);
            lit = mix(lit, back, 0.12 + 0.75 * slant * slant * slant) + g.sunlight.rgb * step(0.985, dot(up, g.sun.xyz)) * 0.8 * sky;
        }
        // Far things go the colour of the air. Under a roof the dark takes them, as below.
        let haze = (1.0 - exp(-away * 0.0065)) * smoothstep(0.1, 0.5, sky);
        lit = mix(lit, mix(g.horizon.rgb, g.zenith.rgb, 0.15), haze);
    }
    // The air itself takes a little of everything with distance.
    let air = select(1.0 - exp(-away * 0.018), 0.0, g.sun.w > 0.5);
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
    var veiled = 0.0;
    if (g.air.x > 0.0) {
        // Smoke: what is behind it goes grey and then goes, in rolls that are as coarse as everything else.
        let end = min(away, 14.0);
        var thick = 0.0;
        for (var k = 0; k < 6; k++) {
            let q = g.eye.xyz + way * end * (f32(k) + bayer(px)) / 6.0;
            let s = smoke_at(q);
            if (s > 0.004) { thick += s * (0.35 + 1.3 * noise(q.xy * 1.3 + vec2f(q.z * 2.0 - g.air.y * 0.16, g.air.y * 0.11))); }
        }
        let much = 1.0 - exp(-thick * end / 6.0 * 0.75 * g.air.x);
        let veil = floor(much * 10.0 + bayer(px)) / 10.0;
        // However thick, it leaves half of what is a few steps off: nobody is blind in it either.
        let thickest = mix(0.5, 0.88, smoothstep(4.0, 10.0, away));
        // It is seen by whatever light there is behind it and round it.
        let light = min(light_at(px).rgb * g.out_.y, vec3f(1.2));
        c = mix(c, g.amb.rgb * 0.25 + vec3f(0.007, 0.005, 0.004) + light * vec3f(0.066, 0.05, 0.038), min(veil, thickest));
        veiled = min(veil, thickest);
    }
    if (g.sun.w > 0.5) { c = weather(c, px, p, n, way, away); }
    // Under the open sky the night has its own light.
    var open = 0.0;
    if (g.sun.w > 0.5) { open = opened(p + vec3f(0.0, 0.0, 0.1)); }
    c = mix(least(c, color.rgb, px, p, n, to_eye, away, veiled, dots), c, open);
    return vec4f(c / g.out_.y, 1.0);
}
