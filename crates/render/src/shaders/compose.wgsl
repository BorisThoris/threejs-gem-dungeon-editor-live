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
/// What a wet floor shows of the room above it: a short walk along the way out, through the picture itself. In fewer and longer
/// steps over standing water, of which there is much.
fn mirrored(p: vec3f, way: vec3f, dots: f32, standing: bool) -> vec3f {
    var s = 0.1 + 0.08 * dots;
    let grow = select(1.33, 1.62, standing); let slack = select(0.45, 0.7, standing); let most = select(14, 9, standing);
    for (var k = 0; k < most; k++) {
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
        if (far > 0.0 && q.w > far + 0.02 && q.w < far + 0.12 + s * slack) {
            if (standing) {
                // Halfway back three times, or whatever has an edge would have it twice.
                var near = s / grow; var hit = px;
                for (var j = 0; j < 3; j++) {
                    let mid = (near + s) * 0.5; let m = place(p + way * mid);
                    let c = vec2i(clamp(vec2f(m.x / m.w * 0.5 + 0.5, 0.5 - m.y / m.w * 0.5), vec2f(0.0), vec2f(0.999)) * g.size.xy);
                    let z = far_of(textureLoad(t1, c, 0));
                    if (z > 0.0 && m.w > z) { s = mid; hit = c; } else { near = mid; }
                }
                let at_hit = textureLoad(t1, hit, 0);
                return shown(light_at(hit).rgb, p + way * s, textureLoad(t0, hit, 0), normal_of(at_hit), far_of(at_hit), -way, dots);
            }
            return shown(light_at(px).rgb, p + way * s, textureLoad(t0, px, 0), normal_of(shape), far, -way, dots);
        }
        s *= grow;
    }
    if (g.sun.w > 0.5) { return heavens(way, dots) * opened(p) * 0.8; }
    return g.amb.rgb * 0.12;
}
/// How standing water lies: calm, with long slow swells and a little of the ripples in its normal. a: 0 where a swell turns over
/// and the picture in it breaks. Those streaks lie on the water, so they are flat to the eye, and the thinner the further off.
fn swell(p: vec3f, n: vec3f, to_eye: vec3f) -> vec4f {
    let time = select(g.eye.w, 0.0, g.wet.z > 0.5);
    let s = noise(p.xy * vec2f(1.1, 1.3) + time * 0.12) + 0.4 * noise(p.yx * 2.7 - time * 0.17) - 0.7 + 0.15 * (n.x + n.y);
    return vec4f(normalize(vec3f(normalize(to_eye.xy + 1e-4) * s * 0.07 + n.xy * 0.06, 1.0)), s);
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
    // By how it shines: from 4 of 15 stone that is damp, from 7 a pool (or iron), 15 standing water.
    let standing = gloss > 0.97;
    if (gloss > 0.25 && n.z > select(0.9, 0.7, standing || gloss < 0.45)) {
        // A pool shines whatever its colour: with the flames that glance off it, and at a slant with the room.
        let light = lamps * g.out_.y;
        let slant = 1.0 - max(dot(n, to_eye), 0.0);
        let glint = light.rgb / max(luma(light.rgb), 0.001) * light.a;
        if (!standing) { lit += (floor(glint * 6.0 + dots) / 6.0) * 0.55 * gloss; }
        if (gloss < 0.45) {
            // Damp has no picture in it, only beads that catch the light, and others as one goes by.
            let q = floor(p.xy * 24.0);
            let bead = 0.62 * noise(q * vec2f(0.37, 0.41) + to_eye.xy * 2.0) + 0.38 * hash(q);
            if (bead > 0.66) { lit += band(min(light.rgb, vec3f(1.5)), dots) * gloss * (0.1 + 0.55 * slant) * (1.0 - smoothstep(6.0, 9.0, away)); }
        } else if (!standing) {
            lit += mirrored(p, reflect(-to_eye, n), dots, false) * gloss * (0.12 + 0.68 * slant * slant * slant);
        } else if (g.sun.w < 0.5) {
            // Under a sky it has that in it, below. No dither: over so much of the picture it would be grit.
            let lie = swell(p, n, to_eye); let turned = abs(lie.w) < 0.045;
            let much = (0.05 + 0.8 * slant * slant) * select(1.0, 0.25, turned);
            lit = mix(lit, band(mirrored(p, reflect(-to_eye, lie.xyz), 0.5, true), 0.5) * vec3f(0.55, 0.7, 0.68), much);
            // A flame lies in it in its own colour, however strong.
            let hue = light.rgb / max(max(light.r, light.g), max(light.b, 0.001));
            lit += hue * hue * floor(min(light.a, 1.0) * 5.0 + 0.5) / 5.0 * (0.1 + 0.9 * slant) * select(1.0, 0.3, turned);
        }
    }
    if (g.sun.w > 0.5) {
        let way = -to_eye; let sky = opened(p + vec3f(0.0, 0.0, 0.1));
        if (gloss > 0.97 && n.z > 0.6) {
            // Standing water has the sky in it, more the flatter one looks.
            let slant = 1.0 - max(dot(n, to_eye), 0.0);
            let up = reflect(way, swell(p, n, to_eye).xyz);
            let back = mirrored(p, vec3f(up.xy, abs(up.z)), dots, true);
            lit = mix(lit, back, 0.12 + 0.75 * slant * slant * slant) + g.sunlight.rgb * step(0.985, dot(up, g.sun.xyz)) * 0.8 * sky;
        }
        // Far things go the colour of the air. Under a roof the dark takes them, as below.
        let haze = (1.0 - exp(-away * 0.0065)) * smoothstep(0.1, 0.5, sky);
        lit = mix(lit, mix(g.horizon.rgb, g.zenith.rgb, 0.15), haze);
    }
    // The air itself takes a little of everything with distance.
    let air = select(1.0 - exp(-away * 0.018), 0.0, g.sun.w > 0.5);
    var c = mix(lit, g.amb.rgb * 0.05, air);
    // The lantern's beam hangs in the dust: a soft cone, streaked where the dust is thicker. It is dust near the lamp that shows:
    // in a great room, with no wall to cut the beam short, all of it would stand there as a lit block, so the deeper the view the less of it.
    let way = normalize(ray(at.xy));
    let cone = beam(way) * beam(way) * g.hand_color[0].a;
    if (cone > 0.01) {
        let end = min(away, 11.0);
        var dust = 0.0;
        for (var k = 0; k < 5; k++) {
            let s = (f32(k) + bayer(px)) / 5.0;
            let q = g.eye.xyz + way * end * s;
            let thick = noise(q.xy * 0.9 + vec2f(q.z * 1.3 + g.eye.w * 0.11, g.eye.w * 0.07)) * noise(q.xy * 3.1 - vec2f(g.eye.w * 0.2, q.z * 2.7));
            dust += thick * exp(-s * end * 0.5) * smoothstep(0.3, 1.5, s * end);
        }
        let glow = dust / 5.0 * end * mix(0.28, 0.05, smoothstep(3.0, 12.0, away)) * cone * g.hand_color[1].a;
        c += vec3f(1.0, 0.6, 0.27) * (floor(glow * 200.0 + bayer(px)) / 200.0) * 0.4;
    }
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
        // It is seen by whatever light there is behind it and round it.
        let light = min(light_at(px).rgb * g.out_.y, vec3f(1.2));
        c = mix(c, g.amb.rgb * 0.25 + vec3f(0.007, 0.005, 0.004) + light * vec3f(0.066, 0.05, 0.038), min(veil, 0.88));
    }
    if (g.sun.w > 0.5) { c = weather(c, px, p, n, way, away); }
    return vec4f(c / g.out_.y, 1.0);
}
