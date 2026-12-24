// What is over the land and how much of it gets to a place, for `above.wgsl`. In a file of its own, for it is long and no shader below
// ground wants it: Direct3D writes every function out wherever it is called, and took 18 s over this in the browser.
// Under a sky heights are always written wide, and as in `reach` nearly every step is one look.
/// How high rock and what is built stands on a solid tile, less how far the top may be from level.
fn top_of(t: vec2i, o: vec4f) -> f32 { return high(t, 1).x - select(0.02, 0.5, o.g > 0.5); }
/// Rock is not square to its tile, and what is far off is not known to a hair: a point of a face may lie in the stone. Then the point
/// to ask about is a little nearer to the eye.
fn outside(p: vec3f) -> vec3f {
    let t = vec2i(floor(p.xy)); let o = tile_at(t);
    if (o.r <= 0.5 || clear_of(o, p.z)) { return p; }
    if (p.z > top_of(t, o)) { return p; }
    let to = g.eye.xyz - p;
    return p + to * min(0.45 / max(length(to.xy), 0.01), 1.0);
}
/// How steep the cones are that hold the land, as `CONE` in level.rs has it.
const CONE: f32 = 0.5;
/// What gets through the crowns between a point and the light: whole flecks of it, on the picture's own grid, that move with the leaves.
/// The deeper the leaves it comes through, the fewer, in one crown or in several. What is within a crown has its own shade already
/// (`tree.rs`). The loop only adds up, and the flecks are asked for once after it: Direct3D writes a short loop out as often as it runs.
fn crowns(p: vec3f, to: vec3f) -> f32 {
    var deep = 0.0;
    for (var i = 0; i < 16; i++) {
        let a = g.crowns[i * 2];
        if (a.w <= 0.0) { break; }
        let b = g.crowns[i * 2 + 1];
        // As if the crown were a ball, one across to its middle.
        let o = (p - a.xyz) * vec3f(a.w, a.w, b.w);
        let far = dot(o, o);
        let near = min(dot(o, b.xyz), 0.0);
        if (far > 1.0) { deep += sqrt(max(1.0 - far + near * near, 0.0)); }
    }
    if (deep <= 0.0) { return 1.0; }
    // Where the light comes through a level as high as crowns are, the same for all of them: so there is no seam between two.
    let at = floor((p.xy + to.xy * ((4.0 - p.z) / max(to.z, 0.05))) * 16.0) / 16.0;
    let q = at + g.wind.xy * sin(dot(at, vec2f(0.3, 0.2)) - g.wind.w) * 0.02;
    let gaps = noise(q * 2.6) * 0.72 + hash(floor(q * 9.0)) * 0.28;
    return step(0.36 + 0.27 * min(deep, 1.7), gaps);
}
/// Whether the sun gets to a point past stone and roofs: over the tops of what is solid, and not through a roof. Nothing round a tile stands higher than the
/// cone that opens upwards from it, so a ray that is over its foot has that much way to go before anything could be in it.
fn past_stone(at: vec3f, to: vec3f) -> f32 {
    let p = outside(at);
    var t = vec2i(floor(p.xy));
    // Under a roof, light only comes in at the side: how high the roof is, or far up where there is none.
    var roof = 1000.0;
    let here = tile_at(t);
    if (here.r < 0.5 && !skyward(here)) { roof = high(t, 0).y; if (p.z >= roof) { roof = 1000.0; } }
    let inv = 1.0 / max(abs(to.xy), vec2f(1e-4));
    let st = select(vec2i(-1), vec2i(1), to.xy > vec2f(0.0));
    let f = p.xy - vec2f(t);
    var next = select(f, 1.0 - f, to.xy > vec2f(0.0)) * inv;
    let flat_ = max(length(to.xy), 1e-4);
    var u = 0.0; var there = false;
    for (var i = 0; i < 36; i++) {
        if (!there) {
            if (p.z + to.z * min(next.x, next.y) > roof) { return 0.0; }
            if (next.x < next.y) { t.x += st.x; u = next.x; next.x += inv.x; } else { t.y += st.y; u = next.y; next.y += inv.y; }
        }
        there = false;
        let z = p.z + to.z * u;
        if (z > g.moon.w) { return 1.0; }
        roof = 1000.0;
        let o = tile_at(t); let sky = skyward(o);
        if (sky && clear_of(o, z)) {
            let over = z + 2.0 - f32(u32(round(o.b * 255.0)) & 63u) * 0.5;
            if (over <= 0.0) { continue; }
            if (to.z >= CONE * flat_) { return 1.0; }
            let far = over / (CONE * flat_ - to.z);
            if (far * flat_ > 1.5) {
                u += far; there = true;
                t = vec2i(floor(p.xy + to.xy * u));
                next = max(abs(vec2f(t + max(st, vec2i(0))) - p.xy) * inv, vec2f(u));
            }
            continue;
        }
        if (o.r > 0.5 && clear_of(o, z)) { continue; }
        if (o.r > 0.5) { if (z < top_of(t, o)) { return 0.0; } continue; }
        let h = high(t, 0);
        if (z < h.x - 0.45) { return 0.0; }
        if (!sky) { if (z < h.y) { roof = h.y; } else if (z < high(t, 1).x) { return 0.0; } }
        if (o.g > 0.0) {
            let c = vec2f(t) + 0.5 - p.xy;
            let k = dot(c, to.xy) / max(dot(to.xy, to.xy), 1e-4);
            if (k > 0.0 && length(c - to.xy * k) < 0.35 && p.z + to.z * k < h.x + o.g * 8.0) { return 0.0; }
        }
    }
    return 1.0;
}
/// How much of the sun gets to a point. The leaves are asked once: what a program calls is written out at each place that calls it.
fn sunlit(at: vec3f, to: vec3f) -> f32 {
    if (past_stone(at, to) <= 0.0) { return 0.0; }
    return crowns(at, to);
}
/// How much of the sky is over a point, 0 to 1: day comes some way in under a roof and dies there, step by step.
fn opened(at: vec3f) -> f32 {
    let p = outside(at);
    let t = vec2i(floor(p.xy)); let o = tile_at(t);
    let roofed = o.r < 0.5 && !skyward(o) && p.z <= high(t, 0).y + 0.1;
    var much = 0.0;
    for (var k = 0; k < 9; k++) {
        // Under a roof each looks further out than the last, so that they do not all lose the sky at one line.
        let far = select(1.6, 1.0 + 0.4 * f32(k * 4 % 9), roofed);
        let t = vec2i(floor(p.xy + vec2f(f32(k % 3) - 1.0, f32(k / 3) - 1.0) * far)); let o = tile_at(t);
        if (skyward(o)) { much += 1.0; }
        else if (roofed) { continue; }
        else if (o.r > 0.5) { if (clear_of(o, p.z) || p.z > top_of(t, o) - 0.08) { much += 1.0; } else { much += 0.25; } }
        else if (p.z > high(t, 0).y + 0.1) { much += 1.0; }
    }
    much /= 9.0;
    // Out of the light an eye still makes out that there is something in there.
    if (roofed) { return 0.14 + 0.8 * much; }
    return 0.45 + 0.55 * much;
}

// --- what is over and beyond the land: stars, sun, moon, clouds, far mountains, the sea, and what is only there now and then.
// Its colours are palette.txt's.
/// 0 to 1, up and down without ever quite repeating.
fn sway(x: f32, t: f32) -> f32 { return 0.5 + 0.28 * sin(x + t) + 0.22 * sin(x * 2.3 - t * 1.7 + 1.3); }
/// Lights in the north: curtains with a hard hem that wanders, green below and violet above, in rays.
fn curtains(way: vec3f, dots: f32) -> vec3f {
    let r = atan2(way.x, -way.y); let t = g.horizon.w;
    var c = vec3f(0.0);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let hem = 0.14 + 0.15 * f + 0.2 * sway(r * 2.7 + f * 4.0, t * 0.05) + 0.012 * sin(r * 17.0 + t * 0.3);
        let h = (way.z - hem) * (2.6 + f);
        if (h <= 0.0) { continue; }
        let rays = 0.25 + 0.75 * sway(r * 29.0 + 4.0 * sin(r * 6.0 + t * 0.07), t * 0.3 + f);
        let there = smoothstep(1.7, 0.7, abs(r)) * smoothstep(0.2, 0.6, sway(r * 2.1 + 2.0 + 3.0 * f, t * 0.03));
        let much = stepped(exp(-h * 2.6) * smoothstep(0.0, 0.05, h) * rays * there, 7.0, dots);
        c += mix(vec3f(0.10, 0.85, 0.42), vec3f(0.42, 0.16, 0.85), stepped(clamp(h * 1.5, 0.0, 1.0), 4.0, dots)) * much * (1.0 - 0.4 * f);
    }
    return c;
}
/// Five places in the open round the houses.
const FROM = array<vec2f, 5>(vec2f(86.5, 75.5), vec2f(76.5, 69.5), vec2f(90.0, 83.5), vec2f(97.5, 71.0), vec2f(76.5, 78.5));
/// Paper lanterns that go up one after the other from the open ground between the houses of the village, and drift off with the wind until they are stars.
fn lanterns(eye: vec3f, way: vec3f) -> vec3f {
    var c = vec3f(0.0);
    for (var k = 0; k < 30; k++) {
        let a = vec2f(f32(k), 3.0);
        let age = fract(hash(a) + g.horizon.w * 0.007);
        let up = age * 34.0;
        let at = vec3f(FROM[k % 5] + 1.6 * (vec2f(hash(a + 5.0), hash(a + 9.0)) - 0.5), 1.0 + up) + vec3f(g.wind.xy * (0.35 + 0.012 * up) + 0.3 * (vec2f(hash(a + 13.0), hash(a + 17.0)) - 0.5), 0.0) * up;
        let to = at - eye; let far = length(to);
        let off = way * far - to;
        let size = max(0.34, far * 0.0035);
        if (dot(way, to) > 0.0 && max(length(off.xy), abs(off.z) * 0.75) < size) {
            c += mix(vec3f(2.4, 0.8, 0.16), vec3f(3.4, 1.7, 0.5), step(off.z, -0.1 * size)) * smoothstep(1.0, 0.8, age);
        }
    }
    return c;
}
/// A rainbow, opposite the sun, in whole colours; and inside it the sky is a little lighter.
fn bow(under: vec3f, way: vec3f, dots: f32) -> vec3f {
    let turn = acos(clamp(-dot(way, g.disc.xyz), -1.0, 1.0));
    var c = under * (1.0 + 0.12 * g.omens.w * step(turn, 0.70));
    let k = (turn - 0.70) / 0.052;
    if (k < 0.0 || k >= 1.0) { return c; }
    let s = floor(k * 6.0 + (dots - 0.5) * 0.5);
    let h = clamp(s / 5.0, 0.0, 1.0);
    // From violet within to red without.
    let hue = clamp(vec3f(max(1.0 - abs(h - 1.0) * 2.2, 0.0) + 0.5 * max(1.0 - h * 4.0, 0.0), 1.0 - abs(h - 0.55) * 2.2, 1.0 - h * 1.9), vec3f(0.0), vec3f(1.0));
    return mix(c, hue * hue * 1.1 + under * 0.25, 0.55 * g.omens.w);
}
/// The stars, on a sphere of their own that goes round once a day about a point over the mountains in the north. Between them a
/// band of milk, broken by dark lanes.
fn stars(way: vec3f, dots: f32) -> vec3f {
    let pole = vec3f(0.0, -0.743, 0.669); let side = vec3f(0.0, 0.669, 0.743);
    let high = dot(way, pole);
    // Right about the pole none is to be seen: something hangs there (`World::empty_sky`).
    if (high > 0.99719) { return vec3f(0.0); }
    // They come up in the east, as the sun does.
    let round = atan2(dot(way, side), way.x) - g.air.w;
    let ring = sqrt(max(1.0 - high * high, 0.0));
    let on = vec3f(ring * cos(round), ring * sin(round), high);
    // Rings of cells about the pole, each with as many as fit it: none is stretched.
    let row = floor(asin(clamp(high, -1.0, 1.0)) * 90.0);
    let many = max(floor(cos((row + 0.5) / 90.0) * 565.0), 1.0);
    let along = fract(round / TAU) * many;
    let cell = vec2f(floor(along), row);
    let one = hash(cell + 3.0);
    let across = dot(on, vec3f(0.42, 0.56, 0.714));
    let milk = clamp(1.0 - abs(across + 0.12 * (sway(on.x * 6.0 + on.y * 4.0, 9.0) - 0.5)) * 4.6, 0.0, 1.0);
    let lane = smoothstep(0.42, 0.62, noise(on.xy * 7.0 + on.z * 5.0) * 0.6 + noise(on.yz * 17.0 + 40.0) * 0.4);
    let glow = stepped(milk * milk * (0.35 + 0.65 * lane), 5.0, dots);
    var c = mix(vec3f(0.07, 0.10, 0.30), vec3f(0.34, 0.26, 0.42), glow) * glow * 0.75;
    let least = 0.962 - 0.07 * milk * lane;
    if (one > least) {
        let bright = (one - least) / (1.0 - least);
        // They come out one after another, the bright ones first.
        let out_ = smoothstep(0.0, 0.1, g.fill.w * 1.1 - 1.0 + bright);
        // Where it stands, down to the drawn pixel: most fill one, a few four.
        let lat = (row + 0.3 + 0.4 * hash(cell + 23.0)) / 90.0;
        let lon = (cell.x + 0.3 + 0.4 * hash(cell + 11.0)) / many * TAU + g.air.w;
        let star = vec3f(cos(lat) * cos(lon), 0.0, 0.0) + side * cos(lat) * sin(lon) + pole * sin(lat);
        let there = place(g.eye.xyz + star); let here = place(g.eye.xyz + way);
        let apart = floor((there.xy / there.w * vec2f(0.5, -0.5) + 0.5) * g.size.xy) - floor((here.xy / here.w * vec2f(0.5, -0.5) + 0.5) * g.size.xy);
        let size = select(0.0, 1.0, bright > 0.965);
        if (out_ > 0.0 && apart.x >= 0.0 && apart.y >= 0.0 && max(apart.x, apart.y) <= size) {
            let hue = hash(cell + 5.0);
            let ink = select(select(vec3f(0.55, 0.74, 1.0), vec3f(1.0, 0.95, 0.85), hue > 0.45), vec3f(1.0, 0.62, 0.38), hue > 0.85);
            c += ink * out_ * (0.10 + 0.28 * bright + 1.0 * pow(bright, 7.0));
        }
    }
    return c;
}
/// Falling stars: a bright head and a tail that thins out behind it.
fn streaks(way: vec3f, dots: f32) -> vec3f {
    var c = vec3f(0.0);
    for (var k = 0; k < 4; k++) {
        let from_ = g.falls[k * 2]; let to = g.falls[k * 2 + 1];
        if (from_.w == 0.0) { continue; }
        let head = normalize(mix(from_.xyz, to.xyz, to.w)); let tail = normalize(mix(from_.xyz, to.xyz, max(to.w - 0.35, 0.0)));
        let run = head - tail;
        let s = clamp(dot(way - tail, run) / max(dot(run, run), 0.000001), 0.0, 1.0);
        let off = distance(way, tail + run * s);
        // As wide as a drawn pixel, and twice that at the head of one that comes down.
        let wide = g.right.w / g.size.x * select(1.1, 2.2, from_.w < 0.0 && s > 0.9);
        if (off < wide) { c += mix(vec3f(0.45, 0.62, 1.0), select(vec3f(1.0, 0.98, 0.92), vec3f(1.6, 1.0, 0.5), from_.w < 0.0), s) * stepped(s * s, 6.0, dots) * abs(from_.w) * 1.6; }
    }
    return c;
}
/// The sky in a direction, and what is so far off that it is only a shape against it.
fn heavens(way: vec3f, dots: f32) -> vec3f {
    let b = blight_toward(way);
    let up = max(way.z, 0.0);
    let to = way.xy / max(length(way.xy), 0.001);
    let sunward = max(dot(to, g.disc.xy / max(length(g.disc.xy), 0.001)), 0.0);
    // Pale where it meets the land and deep overhead.
    let low = tint(SKY_LOW, b).rgb; let mid = tint(SKY_MID, b).rgb; let top = tint(SKY_TOP, b).rgb;
    let h = stepped(clamp(sqrt(up) * 1.12 - 0.04, 0.0, 1.0), 13.0, dots);
    var c = mix(mix(low, mid, clamp(h * 2.3, 0.0, 1.0)), top, clamp(h * 1.75 - 0.72, 0.0, 1.0));
    let s = dot(way, g.disc.xyz); let m = dot(way, g.moon.xyz);
    if (g.fill.w > 0.01 && way.z > 0.0) { c += stars(way, dots) * g.fill.w * smoothstep(0.02, 0.2, way.z) + streaks(way, dots); }
    if (g.omens.y > 0.01 && to.y < 0.3) { c += curtains(way, dots) * g.omens.y; }
    // Round the sun, and along the edge of the world on its side of it.
    let glow = tint(GLOW, b);
    let halo = max(pow(max(s, 0.0), 18.0), pow(sunward, 4.0) * exp(-up * 7.0) * 0.8) * clamp(glow.a, 0.0, 1.0);
    c = mix(c, glow.rgb, stepped(halo, 7.0, dots) * 0.85);
    if (s > 0.9988) { c = vec3f(5.0, 4.2, 2.9); }
    if (m > 0.9990) { let k = noise(way.xy * 90.0 + 4.0); c = mix(c, mix(vec3f(0.86, 0.93, 1.05), vec3f(1.1, 0.24, 0.12), g.omens.x) * (0.8 + 0.5 * step(0.45, k)), 0.3 + 0.7 * step(0.1, g.fill.w)); }
    if (way.z > 0.015) {
        // clouds: on a sheet a good way up, lit from the side of the sun.
        let q = way.xy / (way.z + 0.09) * 1.5 + vec2f(g.horizon.w * 0.012, g.horizon.w * 0.004);
        let thick = noise(q) * 0.55 + noise(q * 2.3 + 7.0) * 0.3 + noise(q * 5.1 + 3.0) * 0.15;
        let edge = mix(0.66, 0.28, g.sunlight.w);
        let body = smoothstep(edge, edge + 0.16, thick);
        let k = stepped(body, 3.0, dots);
        let q2 = q + g.sun.xy * 0.2;
        let beyond_ = noise(q2) * 0.55 + noise(q2 * 2.3 + 7.0) * 0.3 + 0.075; // the finest of it would not show
        let lit = stepped(clamp((thick - beyond_) * 5.0 + 0.62 - 0.35 * body, 0.0, 1.0), 4.0, dots);
        var white = mix(tint(CLOUD_SHADE, b).rgb, tint(CLOUD_LIT, b).rgb, lit);
        white = mix(white, tint(CLOUD_HEAVY, b).rgb, smoothstep(0.6, 1.0, g.sunlight.w) * (1.0 - lit) * 0.8);
        white = mix(white, tint(CLOUD_RIM, b).rgb, step(body, 0.5) * pow(max(s, 0.0), 6.0));
        c = mix(c, white, k * smoothstep(0.015, 0.12, way.z));
    }
    if (g.omens.w > 0.01) { c = bow(c, way, dots); }
    // Mountains to the north and the west; to the south and the east a few islands. The further off, the more of the air.
    let round = atan2(way.y, way.x);
    let land = clamp(0.5 - 0.75 * dot(to, vec2f(0.6, 1.0)), 0.0, 1.0);
    let flat_ = way.z / max(length(way.xy), 0.01);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let r = round * (9.0 - 3.0 * f) + f * 40.0 + 100.0;
        let broad = noise(vec2f(r, f));
        let high = (broad * 0.66 + noise(vec2f(r * 2.7, f + 9.0)) * 0.26 + noise(vec2f(r * 9.0, f + 3.0)) * 0.08) * mix(0.03, 0.46 - 0.2 * f, land) - mix(0.022, 0.05, land);
        if (flat_ < high && flat_ > -0.02) {
            // Snow lies from a line that wanders, further down in the gullies, and thins out towards it.
            let gully = noise(vec2f(r * 6.0 + flat_ * 9.0, f + 21.0));
            let line = 0.25 - 0.1 * broad + 0.1 * gully;
            let snow = stepped(clamp((flat_ - line) * 14.0, 0.0, 1.0), 3.0, dots);
            // A side to the sun and a side away from it, by the way the slope runs.
            let side = noise(vec2f(r * 3.1 + flat_ * 4.0, f + 40.0)) - noise(vec2f(r * 3.1 + 0.35 + flat_ * 4.0, f + 40.0));
            let faces = step(0.0, side * select(-1.0, 1.0, to.x * g.sun.y - to.y * g.sun.x > 0.0) + 0.03);
            let near = tint(RIDGE_NEAR, b).rgb; let far = tint(RIDGE_FAR, b).rgb;
            let rock = mix(near, far, 0.65 * (1.0 - f) + 0.22 * faces + stepped(clamp(0.5 - flat_ * 3.0, 0.0, 0.5), 8.0, dots) * 0.6);
            c = mix(rock, mix(far, tint(RIDGE_SNOW, b).rgb, 0.55 + 0.45 * faces), snow * (0.75 + 0.25 * f));
        }
    }
    return c;
}
/// All that is not land: the sky, and with `sea` the sea out to where they meet.
fn beyond(eye: vec3f, way: vec3f, dots: f32, sea: bool) -> vec3f {
    if (!sea || way.z >= -0.0015) {
        let c = heavens(way, dots);
        if (g.omens.z > 0.01) { return c + lanterns(eye, way) * g.omens.z; }
        return c;
    }
    let b = blight_toward(way);
    let far = (eye.z - g.zenith.w) / -way.z;
    let p = eye.xy + way.xy * far;
    let small = 1.0 / (1.0 + far * 0.03);
    let wave = noise(p * vec2f(0.5, 1.1) * small + g.eye.w * vec2f(0.2, 0.35)) + 0.5 * noise(p * vec2f(1.7, 3.1) * small - g.eye.w * vec2f(0.3, 0.2));
    let slant = 1.0 - clamp(-way.z, 0.0, 1.0);
    let light = clamp(slant * slant * slant * 0.45 + (stepped(clamp(wave * 0.66, 0.0, 1.0), 4.0, dots) - 0.4) * 0.6, 0.0, 1.0);
    var c = mix(tint(SEA_DEEP, b).rgb, tint(SEA_LIGHT, b).rgb, light);
    let glint = max(dot(reflect(way, normalize(vec3f((wave - 0.75) * 0.3, (wave - 0.6) * 0.2, 1.0))), g.sun.xyz), 0.0);
    c += g.sunlight.rgb * step(0.975, glint) * 0.55;
    return mix(c, tint(SKY_LOW, b).rgb, (1.0 - exp(-far * 0.004)) * 0.7);
}
