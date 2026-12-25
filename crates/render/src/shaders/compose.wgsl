// Colour x light, and what is only dark. t0: colour, t1: shape, t2: light. There are two of it: with `roof.wgsl` before it for below
// ground, with `above.wgsl` for the land.
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
/// The light on a pixel. Where light is coarser than the scene: that of the first of the places round it that is on the same
/// surface and faces the same way, so that nothing shines through an edge. Where the scene is finer than the art, first of all where the
/// middle of its texel is, so that a texel has one light all over, as if it had been asked for itself.
fn light_on(px: vec2i, far: f32, n: vec3f, p: vec3f) -> vec4f {
    let k = i32(g.fine.w);
    if (k == 1) { return textureLoad(t2, px, 0); }
    let own = px / k; let off = min(px - own * k, vec2i(1));
    let q = place((vec3f(texel_of(p, n)) + 0.5) / PPU);
    let mid = vec2i(floor(((q.xy / q.w * vec2f(0.5, -0.5) + 0.5) * g.size.xy - 0.5) / f32(k) + 0.5));
    let most = vec2i(textureDimensions(t2)) - 1;
    for (var i = select(0, -1, g.clouds.w > 1.0); i < 4; i++) {
        let to = select(own + vec2i(i & 1, i >> 1u) * off, mid, i < 0);
        if (any(to < vec2i(0)) || any(to > most)) { continue; }
        let s = textureLoad(t1, min(to * k, vec2i(g.size.xy) - 1), 0);
        if (abs(far_of(s) - far) < 0.03 + far * 0.03 && dot(normal_of(s), n) > 0.85) { return textureLoad(t2, to, 0); }
    }
    return textureLoad(t2, own, 0);
}
/// What a pixel of the scene shows by the light on it, with `dots` to dither its light by; a: how much of the sky is over it.
fn shown(lamps: vec3f, p: vec3f, color: vec4f, n: vec3f, away: f32, to_eye: vec3f, dots: f32) -> vec4f {
    let light = rolled(lamps * g.out_.y, 2.8, 2.8);
    // Beyond the lamp: only enough to doubt what you see.
    let faint = g.amb.rgb * (0.6 + 0.4 * n.z + 0.35 * max(dot(n, to_eye), 0.0)) * exp(-away * g.amb.a);
    let day = daylight(p, n, faint, sheer(gloss_of(color.a), n));
    var lamp = lamplight(light, day.sky) * day.lamp; var open = day.light;
    if (ABOVE) {
        // An eye takes for white what throws everything back, and sees only a tint of the lamp on it. What is that bright is held
        // back early, or all its hollows would drown in white.
        let white = white_of(color.rgb);
        if (white > 0.0) {
            lamp = mix(lamp, vec3f(max(lamp.r, max(lamp.g, lamp.b))) * vec3f(1.0, 0.86, 0.66), 0.5 * white);
            // Snow gives back four times what stone does, so an eye that is used to the snow sees a fire on it by how it falls off.
            lamp = mix(lamp, rolled(lamp * 0.17, 0.3, 0.5), white); open = mix(open, rolled(open, 0.8, 0.5), white);
        }
    }
    return vec4f(color.rgb * (band(lamp, dots) + open) + color.rgb * glow_of(color.a) * 2.6, day.sky);
}
/// The least there is to see by, whatever has gone out. Every grain holds a little ether, and that glimmers in the grain's own
/// colour, too faintly for any but an eye that has no other light. No rule counts it, and nobody is found by it.
/// So far off, in tiles, all of it is seen; and by there no more than a trace, for the big shapes.
const LEAST_NEAR: f32 = 2.0;
const LEAST_FAR: f32 = 11.0;
const LEAST_TRACE: f32 = 0.12;
fn least(c: vec3f, color: vec3f, px: vec2i, p: vec3f, n: vec3f, to_eye: vec3f, away: f32, dots: f32) -> vec3f {
    let own = max(luma(color), 0.002); let now = luma(c);
    // The way a surface faces is what tells a wall from a floor and a step from its edge; what faces down has least.
    let shape = 0.22 + 0.42 * max(n.z, 0.0) + 0.42 * max(dot(n, to_eye), 0.0) + 0.1 * min(n.z, 0.0);
    // Pale stuff more than soot. Smoke, steam and the like take little of it close by, and more further off.
    let want = LEAST * shape * (0.25 + 2.4 * pow(own, 0.7)) * mix(1.0, LEAST_TRACE, smoothstep(LEAST_NEAR, LEAST_FAR, away)) * (0.92 + 0.16 * dots);
    // Only what is darker than that is raised, and only up to it: where there is light nothing changes.
    if (now >= want) { return c; }
    return c + mix(vec3f(0.85, 1.0, 1.2), color / own, 0.8) * max(want * (1.0 - 0.6 * cornered(px, p, n, away)) - now, 0.0);
}
/// How much of what is hot may bleed into its surroundings, for the bloom. A halo is as wide on the screen near by as far off, and so many
/// hot grains a step away would lay a haze over the face they are in.
fn bleeds(away: f32) -> f32 { return mix(0.15, 1.0, smoothstep(1.0, 3.5, away)); }
/// What of the picture is met on a way: `much` of it, 0 if there is nothing.
struct Glance { px: vec2i, p: vec3f, n: vec3f, away: f32, much: f32 }
/// What a wet floor shows of the room above it: a short walk along the way out, through the picture itself. In fewer and longer
/// steps over standing water, of which there is much, and then halfway back three times, or whatever has an edge would have it twice.
fn glance(p: vec3f, way: vec3f, dots: f32, standing: bool) -> Glance {
    var s = 0.1 + 0.08 * dots; var near = 0.0; var end = 0.0; var halved = 0;
    var met = Glance(vec2i(0), p, way, 0.0, 0.0);
    let grow = select(1.33, 1.62, standing); let slack = select(0.45, 0.7, standing);
    for (var k = 0; k < select(14, 9 + halved, standing); k++) {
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
            // As far off as that is: where the way gets there, and as far down in the picture as that is over it. One and the same
            // row all the way would be streaks.
            let ahead = dot(way, g.fwd.xyz);
            let to = place(p + way * clamp((far - dot(p - g.eye.xyz, g.fwd.xyz)) / max(ahead, 0.01), s, 60.0));
            let over = vec2f(to.x / to.w * 0.5 + 0.5, to.y / to.w * 0.5 - 0.5);
            // Back down as long as that is the same thing, and else to and fro in the little there is of it.
            var there = vec2i(clamp(vec2f(over.x, min(over.y, 0.6)), vec2f(0.0, 0.004), vec2f(0.999)) * g.size.xy);
            var its = textureLoad(t1, there, 0);
            if (far_of(its) <= 0.0 || abs(far_of(its) - far) > 0.25 * far) {
                there = vec2i(clamp(vec2f(over.x, min(abs(over.y), 0.08)), vec2f(0.0, 0.004), vec2f(0.999)) * g.size.xy);
                its = textureLoad(t1, there, 0);
            }
            if (far_of(its) <= 0.0 || abs(far_of(its) - far) > 0.25 * far) { return Glance(px, p, normal_of(shape), far, 0.7); }
            return Glance(there, p, normal_of(its), far_of(its), 0.7);
        }
        if (far > 0.0 && q.w > far + 0.02 && q.w < far + 0.12 + s * slack) { met = Glance(px, p + way * s, normal_of(shape), far, 1.0); end = s; } else { near = s; }
        if (end == 0.0) { s *= grow; continue; }
        if (!standing || halved == 3) { break; }
        halved++;
        s = (near + end) * 0.5;
    }
    return met;
}
/// How standing water lies: calm, with long slow swells and a little of the ripples in its normal. a: 0 where a swell turns over
/// and the picture in it breaks. Those streaks lie on the water, so they are flat to the eye, and the thinner the further off.
fn swell(p: vec3f, n: vec3f, to_eye: vec3f) -> vec4f {
    let time = select(g.eye.w, 0.0, g.wet.z > 0.5);
    var s = 0.15 * (n.x + n.y) - 0.7;
    // The long ones, then shorter ones that go the other way.
    var q = vec3f(p.xy * vec2f(1.1, 1.3) + time * 0.12, 1.0);
    for (var k = 0; k < 2; k++) { s += noise(q.xy) * q.z; q = vec3f(p.yx * 2.7 - time * 0.17, 0.4); }
    return vec4f(normalize(vec3f(normalize(to_eye.xy + 1e-4) * s * 0.07 + n.xy * 0.06, 1.0)), s);
}
// `sky.wgsl` says why nothing long is called from two places here: each call is another copy for some compilers to chew on.
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let color = textureLoad(t0, px, 0);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    let bare = far <= 0.0;
    if (bare && !ABOVE) { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let ahead = ray(at.xy); let way = normalize(ahead);
    var p = g.eye.xyz + way * 200.0; var n = vec3f(0.0); let grid = bayer(px); var away = 200.0; var dots = grid;
    var lit = vec3f(0.0); var slant = 0.0; var lamps = vec4f(0.0); var sky = 0.0;
    let gloss = gloss_of(color.a);
    // By how it shines: from 4 of 15 stone that is damp, from 7 a pool (or iron), 15 standing water.
    var wet = false; var pool = false; var water = false; var lie = vec4f(0.0); var out_way = way; var up = way;
    var back = vec3f(0.0); var seen = Glance(px, p, n, 0.0, 0.0);
    if (!bare) {
        n = normal_of(shape);
        p = g.eye.xyz + ahead * far;
        away = distance(p, g.eye.xyz);
        // The dither belongs to the texels. Where those are smaller than pixels it would only crawl, so it stops.
        dots = mix(bayer3(texel_of(p, n)), 0.5, smoothstep(7.0, 10.0, away / finer()));
        let to_eye = normalize(g.eye.xyz - p);
        lamps = light_on(px, far, n, p);
        let lens = g.wet.x > 0.5;
        // The inspector's lens: its own colours, flat but for the way they face, and the rest of the world almost out.
        if (lens && glow_of(color.a) > 0.97) { return vec4f(color.rgb * (0.6 + 0.4 * max(dot(n, to_eye), 0.0)) / g.out_.y, 1.0); }
        slant = 1.0 - max(dot(n, to_eye), 0.0);
        wet = !lens && n.z > 0.7 && gloss > 0.25 && gloss < 0.97;
        pool = wet && n.z > 0.9 && gloss >= 0.45;
        water = !lens && n.z > 0.6 && gloss > 0.97;
        if (water) { lie = swell(p, n, to_eye); }
        out_way = reflect(-to_eye, select(n, lie.xyz, water));
        up = select(out_way, vec3f(out_way.xy, abs(out_way.z)), water);
        // First what is here, then what it mirrors.
        for (var k = 0; k < 2; k++) {
            var on = Glance(px, p, n, away, 1.0); var by = lamps.rgb; var from_ = to_eye;
            if (k == 1) {
                if (!pool && !water) { break; }
                // Feet stand as high as the ground round water, and that lies `SUNK` over it (land.rs). So it mirrors from up there, or
                // whoever wades has a gap between them and their picture.
                seen = glance(p + way * select(0.0, 0.12 / min(way.z, -0.05), water), up, select(dots, 0.5, water), water);
                if (seen.much <= 0.0) { break; }
                on = seen; by = light_at(seen.px).rgb; from_ = -up;
            }
            let got = shown(by, on.p, textureLoad(t0, on.px, 0), on.n, on.away, from_, select(dots, 0.5, water && k == 1 && !ABOVE));
            if (k == 0) { lit = got.rgb; sky = got.a; } else { back = got.rgb * seen.much; }
        }
        if (lens) { return vec4f(vec3f(luma(lit)) * 0.16 / g.out_.y, 1.0); }
    }
    if (bare || ((pool || water) && seen.much == 0.0)) { back = open_air(up, bare, sky, dots); }
    if (bare) {
        lit = back;
        if (g.wet.x > 0.5) { return vec4f(vec3f(luma(lit)) * 0.16 / g.out_.y, 1.0); }
    }
    if (wet) {
        // With the flames that glance off it, and a pool at a slant with the room. Damp has no picture in it.
        let light = lamps * g.out_.y;
        let glint = light.rgb / max(luma(light.rgb), 0.001) * light.a;
        lit += (floor(glint * 6.0 + dots) / 6.0) * 0.55 * gloss + back * gloss * (0.12 + 0.68 * slant * slant * slant);
    }
    var c = lit;
    if (!bare) {
        if (water) { lit = in_water(lit, back, lamps * g.out_.y, slant, abs(lie.w) < 0.045, out_way, sky); }
        c = far_off(lit, p, away, sky);
    }
    c = weathered(c, px, p, n, way, away);
    // Under the open sky the night has its own light.
    if (!bare && sky < 1.0) { c = mix(least(c, color.rgb, px, p, n, -way, away, dots), c, sky); }
    return vec4f(c / g.out_.y, bleeds(away));
}
