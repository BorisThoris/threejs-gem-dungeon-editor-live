// Colour x light, and what is only dark. t0: colour, t1: shape, t2: light. There are two of it: with `roof.wgsl` before it for below
// ground, with `above.wgsl` for the land.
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
/// What a pixel of the scene shows by the light on it, with `dots` to dither its light by; a: how much of the sky is over it.
fn shown(lamps: vec3f, p: vec3f, color: vec4f, n: vec3f, away: f32, to_eye: vec3f, dots: f32) -> vec4f {
    let light = rolled(lamps * g.out_.y, 2.8, 2.8);
    // Beyond the lamp: only enough to doubt what you see.
    let faint = g.amb.rgb * (0.6 + 0.4 * n.z + 0.35 * max(dot(n, to_eye), 0.0)) * exp(-away * g.amb.a);
    let day = daylight(p, n, faint);
    return vec4f(color.rgb * (band(lamplight(light, day.sky) * day.lamp, dots) + day.light) + color.rgb * glow_of(color.a) * 2.6, day.sky);
}
/// What hangs in the air besides smoke, over what is there already. Each kind has a grain of its own, so that nobody needs its
/// colour: steam comes in rolls, spores in specks, fumes in threads that stand, foul air in thin beds that lie on each other.
fn gases(under: vec3f, px: vec2i, way: vec3f, away: f32) -> vec3f {
    let end = min(away, 14.0); let t = g.air.y;
    var sum = vec4f(0.0);
    for (var k = 0; k < 8; k++) {
        let q = g.eye.xyz + way * end * (f32(k) + bayer(px)) / 8.0;
        let much = gas_at(q);
        if (much.x + much.y + much.z + much.w < 0.004) { continue; }
        let roll = noise(q.xy * 1.7 + vec2f(q.z * 1.1 - t * 0.35, t * 0.2 - q.z * 1.6)) * 0.7 + noise(q.xy * 4.3 + vec2f(q.z * 3.7 - t * 0.7, q.z * 2.0)) * 0.3;
        let thread = noise(q.xy * 5.5 + vec2f(sin(q.z * 3.0 + t * 0.6), cos(q.z * 2.3 - t * 0.5)) * 0.35);
        let bed = sin(q.z * 26.0 + noise(q.xy * 1.4 + t * 0.12) * 9.0 + t * 0.9);
        sum += much * vec4f(1.7 * smoothstep(0.2, 0.75, roll), 0.16, 1.5 * smoothstep(0.5, 0.8, thread), 0.5 * smoothstep(-0.3, 0.9, bed) + 0.08);
    }
    // Specks: one here and there in the air near by, each where it is and not where the pixel is.
    var specks = 0.0;
    for (var k = 0; k < 4; k++) {
        let far = 0.9 + f32(k) * 0.9;
        if (far > away) { break; }
        let q = g.eye.xyz + way * far + vec3f(t * 0.05, -t * 0.03, -t * 0.06);
        let s = floor(q * 130.0 / far);
        let here = gas_at(g.eye.xyz + way * far).y;
        if (here > 0.02 && hash(s.xy + vec2f(s.z * 13.7, s.z * 5.1)) > 1.0 - 0.03 * sqrt(here)) { specks = 1.0; }
    }
    sum *= end / 8.0 * g.air.x;
    let all = sum.x + sum.y + sum.z + sum.w;
    if (all < 0.002 && specks == 0.0) { return under; }
    let light = min(light_at(px).rgb * g.out_.y, vec3f(1.2)) + g.amb.rgb * 0.6 + 0.02;
    let tint = (sum.x * vec3f(0.42, 0.47, 0.5) + sum.y * vec3f(0.36, 0.2, 0.09) + sum.z * vec3f(0.17, 0.045, 0.3) + sum.w * vec3f(0.2, 0.24, 0.045)) / max(all, 0.002);
    let veil = floor((1.0 - exp(-all)) * 12.0 + bayer(px)) / 12.0;
    let c = mix(under, light * tint, min(veil, 0.84));
    return mix(c, light * vec3f(0.95, 0.5, 0.2), specks * (0.45 + 0.4 * g.air.x));
}
/// The least there is to see by, whatever has gone out. Every grain holds a little ether, and that glimmers in the grain's own
/// colour, too faintly for any but an eye that has no other light. No rule counts it, and nobody is found by it.
const LEAST: f32 = 0.030;
/// So far off, in tiles, all of it is seen; and by there no more than a trace, for the big shapes.
const LEAST_NEAR: f32 = 2.0;
const LEAST_FAR: f32 = 11.0;
const LEAST_TRACE: f32 = 0.12;
fn least(c: vec3f, color: vec3f, px: vec2i, p: vec3f, n: vec3f, to_eye: vec3f, away: f32, thick: f32, dots: f32) -> vec3f {
    let own = max(luma(color), 0.002); let now = luma(c);
    // The way a surface faces is what tells a wall from a floor and a step from its edge; what faces down has least.
    let shape = 0.22 + 0.42 * max(n.z, 0.0) + 0.42 * max(dot(n, to_eye), 0.0) + 0.1 * min(n.z, 0.0);
    // Pale stuff more than soot. Smoke, steam and the like take little of it close by, and more further off.
    let want = LEAST * shape * (0.25 + 2.4 * pow(own, 0.7)) * mix(1.0, LEAST_TRACE, smoothstep(LEAST_NEAR, LEAST_FAR, away)) * (1.0 - 0.65 * thick * smoothstep(3.0, 7.0, away)) * (0.92 + 0.16 * dots);
    // Only what is darker than that is raised, and only up to it: where there is light nothing changes.
    if (now >= want) { return c; }
    return c + mix(vec3f(0.85, 1.0, 1.2), color / own, 0.8) * max(want * (1.0 - 0.6 * cornered(px, p, n, away)) - now, 0.0);
}
/// What of the picture is met on a way: `much` of it, 0 if there is nothing.
struct Glance { px: vec2i, p: vec3f, n: vec3f, away: f32, much: f32 }
/// What a wet floor shows of the room above it: a short walk along the way out, through the picture itself.
fn glance(p: vec3f, way: vec3f, dots: f32) -> Glance {
    var s = 0.1 + 0.08 * dots;
    for (var k = 0; k < 14; k++) {
        let q = place(p + way * s);
        if (q.w < 0.1) { break; }
        let at = vec2f(q.x / q.w * 0.5 + 0.5, 0.5 - q.y / q.w * 0.5);
        if (at.x < 0.0 || at.x >= 1.0 || at.y >= 1.0) { break; }
        // Over the top of the picture there is more of what is at the top of it.
        let px = vec2i(vec2f(at.x, max(at.y, 0.004)) * g.size.xy);
        let shape = textureLoad(t1, px, 0);
        let far = far_of(shape);
        if (at.y < 0.0) {
            if (ABOVE && far <= 0.0) { break; }
            return Glance(px, p, normal_of(shape), far, 0.7);
        }
        if (far > 0.0 && q.w > far + 0.02 && q.w < far + 0.12 + s * 0.45) { return Glance(px, p + way * s, normal_of(shape), far, 1.0); }
        s *= 1.33;
    }
    return Glance(vec2i(0), p, way, 0.0, 0.0);
}
// `sky.wgsl` says why nothing long is called from two places here: each call is another copy for some compilers to chew on.
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let color = textureLoad(t0, px, 0);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    let bare = far <= 0.0;
    if (bare && !ABOVE) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let way = normalize(ray(at.xy));
    var p = g.eye.xyz + way * 200.0; var n = vec3f(0.0); var away = 200.0; var dots = bayer(px);
    var lit = vec3f(0.0); var slant = 0.0; var lamps = vec4f(0.0); var sky = 0.0; var veiled = 0.0;
    let gloss = gloss_of(color.a);
    // A pool shines whatever its colour. Standing water has the sky in it, more the flatter one looks.
    var pool = false; var water = false; var out_way = way; var up = way;
    var back = vec3f(0.0); var seen = Glance(px, p, n, 0.0, 0.0);
    if (!bare) {
        n = normal_of(shape);
        p = g.eye.xyz + ray(at.xy) * far;
        away = distance(p, g.eye.xyz);
        // The dither belongs to the texels. Where those are smaller than pixels it would only crawl, so it stops.
        dots = mix(bayer3(texel_of(p, n)), 0.5, smoothstep(7.0, 10.0, away));
        let to_eye = normalize(g.eye.xyz - p);
        lamps = light_on(px, far, n);
        let lens = g.wet.x > 0.5;
        // The inspector's lens: its own colours, flat but for the way they face, and the rest of the world almost out.
        if (lens && glow_of(color.a) > 0.97) { return vec4f(color.rgb * (0.6 + 0.4 * max(dot(n, to_eye), 0.0)) / g.out_.y, 1.0); }
        slant = 1.0 - max(dot(n, to_eye), 0.0);
        out_way = reflect(-to_eye, n);
        pool = !lens && n.z > 0.9 && gloss > 0.25 && gloss < 0.97;
        water = !lens && ABOVE && gloss > 0.97 && n.z > 0.6;
        up = select(out_way, vec3f(out_way.xy, abs(out_way.z)), water);
        // First what is here, then what it mirrors.
        for (var k = 0; k < 2; k++) {
            var on = Glance(px, p, n, away, 1.0); var by = lamps.rgb; var from_ = to_eye;
            if (k == 1) {
                if (!pool && !water) { break; }
                seen = glance(p, up, dots);
                if (seen.much <= 0.0) { break; }
                on = seen; by = light_at(seen.px).rgb; from_ = -up;
            }
            let got = shown(by, on.p, textureLoad(t0, on.px, 0), on.n, on.away, from_, dots);
            if (k == 0) { lit = got.rgb; sky = got.a; } else { back = got.rgb * seen.much; }
        }
        if (lens) { return vec4f(vec3f(luma(lit)) * 0.16 / g.out_.y, 1.0); }
    }
    if (bare || ((pool || water) && seen.much == 0.0)) { back = open_air(up, bare, sky, dots); }
    if (bare) {
        lit = back;
        if (g.wet.x > 0.5) { return vec4f(vec3f(luma(lit)) * 0.16 / g.out_.y, 1.0); }
    }
    if (pool) {
        // With the flames that glance off it, and at a slant with the room.
        let light = lamps * g.out_.y;
        let glint = light.rgb / max(luma(light.rgb), 0.001) * light.a;
        lit += (floor(glint * 6.0 + dots) / 6.0) * 0.55 * gloss + back * gloss * (0.12 + 0.68 * slant * slant * slant);
    }
    var c = lit;
    if (!bare) {
        if (water) { lit = mix(lit, back, 0.12 + 0.75 * slant * slant * slant) + sun_in(out_way) * sky; }
        c = far_off(lit, p, away, sky);
    }
    // The lantern's beam hangs in the dust: a soft cone, streaked where the dust is thicker. It is dust near the lamp that shows:
    // in a great room, with no wall to cut the beam short, all of it would stand there as a lit block, so the deeper the view the less of it.
    let cone = select(beam(way) * beam(way) * dust(sky), 0.0, bare) * g.hand_color[0].a;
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
    if (g.air.x > 0.0 && !bare) {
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
        veiled = min(veil, mix(0.5, 0.88, smoothstep(4.0, 10.0, away)));
        // It is seen by whatever light there is behind it and round it.
        let light = min(light_at(px).rgb * g.out_.y, vec3f(1.2));
        c = mix(c, g.amb.rgb * 0.25 + vec3f(0.007, 0.005, 0.004) + light * vec3f(0.066, 0.05, 0.038), veiled);
        if (g.soak.z > 0.5) { c = gases(c, px, way, away); }
    }
    c = weathered(c, px, p, n, way, away);
    // Under the open sky the night has its own light.
    if (!bare && sky < 1.0) { c = mix(least(c, color.rgb, px, p, n, -way, away, veiled, dots), c, sky); }
    return vec4f(c / g.out_.y, 1.0);
}
