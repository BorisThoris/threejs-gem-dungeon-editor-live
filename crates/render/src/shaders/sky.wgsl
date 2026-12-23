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
    var deep = 0.0; var most = 0.0; var at = vec3f(0.0); var foot = vec2f(0.0);
    for (var i = 0; i < 16; i++) {
        let a = g.crowns[i * 2];
        if (a.w <= 0.0) { break; }
        let b = g.crowns[i * 2 + 1];
        let size = vec3f(a.w, a.w, b.x);
        let o = (p - a.xyz) / size;
        let d = to / size;
        let near = -dot(o, d) / dot(d, d);
        let off = o + d * near;
        let in_ = 1.0 - dot(off, off);
        if (dot(o, o) < 1.0 || near <= 0.0 || in_ <= 0.0) { continue; }
        deep += sqrt(in_);
        // Where the light goes through the middle of the one that has most of it, seen from where it comes.
        if (in_ > most) { most = in_; at = vec3f((p + to * near - a.xyz).xy, b.y); foot = a.xy; }
    }
    if (deep <= 0.0) { return 1.0; }
    let q = floor(at.xy * 16.0) / 16.0 + blows_at(foot) * 0.03;
    let gaps = noise(q * 2.3 + at.z) * 0.62 + noise(q * 6.1 + at.z * 3.0) * 0.38;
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
/// How much of the sky is over a point, 0 to 1: day comes some way in under a roof and dies there.
fn opened(at: vec3f) -> f32 {
    let p = outside(at);
    var much = 0.0;
    for (var k = 0; k < 9; k++) {
        let t = vec2i(floor(p.xy + vec2f(f32(k % 3) - 1.0, f32(k / 3) - 1.0) * 1.6)); let o = tile_at(t);
        if (skyward(o)) { much += 1.0; }
        else if (o.r > 0.5) { if (clear_of(o, p.z) || p.z > top_of(t, o) - 0.08) { much += 1.0; } else { much += 0.25; } }
        else if (p.z > high(t, 0).y + 0.1) { much += 1.0; }
    }
    much /= 9.0;
    let t = vec2i(floor(p.xy)); let o = tile_at(t);
    if (o.r < 0.5 && !skyward(o) && p.z <= high(t, 0).y + 0.1) { return much * much * 1.2; }
    return 0.45 + 0.55 * much;
}
/// The sky in a direction, and what is so far off that it is only a shape against it.
fn heavens(way: vec3f, dots: f32) -> vec3f {
    let up = max(way.z, 0.0);
    var c = mix(g.horizon.rgb, g.zenith.rgb, floor(pow(up, 0.55) * 14.0 + dots) / 14.0);
    let s = dot(way, g.disc.xyz); let m = dot(way, g.moon.xyz);
    let day = luma(g.sunlight.rgb);
    if (g.fill.w > 0.01 && way.z > 0.0) {
        let q = floor(vec2f(atan2(way.y, way.x) * 90.0, way.z * 130.0));
        let h = hash(q);
        if (h > 0.988) { c += vec3f(0.55, 0.62, 0.8) * g.fill.w * (h - 0.985) * 60.0 * smoothstep(0.02, 0.25, way.z); }
    }
    c += g.horizon.rgb * vec3f(1.0, 0.75, 0.5) * floor(pow(max(s, 0.0), 24.0) * 5.0 + dots) / 5.0 * 0.35 * step(-0.12, g.disc.z);
    if (s > 0.9988) { c = vec3f(5.0, 4.2, 2.9); }
    if (m > 0.9990) { let k = noise(way.xy * 90.0 + 4.0); c = vec3f(0.78, 0.84, 0.95) * (0.75 + 0.5 * step(0.45, k)) * (0.35 + 0.65 * step(0.1, g.fill.w)); }
    if (way.z > 0.015) {
        // Clouds on a sheet a good way up, flat below and lit from the side of the sun.
        let q = way.xy / (way.z + 0.09) * 1.5 + vec2f(g.horizon.w * 0.012, g.horizon.w * 0.004);
        let thick = noise(q) * 0.55 + noise(q * 2.3 + 7.0) * 0.3 + noise(q * 5.1 + 3.0) * 0.15;
        let edge = mix(0.66, 0.28, g.sunlight.w);
        let body = smoothstep(edge, edge + 0.16, thick);
        let k = floor(body * 4.0 + dots) / 4.0;
        let lit = noise((q + g.sun.xy * 0.22) * 2.3 + 7.0);
        let white = mix(g.fill.rgb * 1.05 + g.horizon.rgb * 0.35, g.fill.rgb * 0.75 + g.horizon.rgb * 0.15, clamp(lit * 0.7 + body * 0.5 - 0.3, 0.0, 1.0)) + g.sunlight.rgb * 0.1 * (1.0 - lit);
        c = mix(c, white, k * smoothstep(0.015, 0.14, way.z) * 0.9);
    }
    // Mountains to the north and the west; to the south and the east a few islands.
    let round = atan2(way.y, way.x);
    let land = clamp(0.5 - 0.75 * (way.x * 0.6 + way.y) / max(length(way.xy), 0.01), 0.0, 1.0);
    let flat_ = way.z / max(length(way.xy), 0.01);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let r = round * (9.0 - 3.0 * f) + f * 40.0 + 100.0;
        let high = (noise(vec2f(r, f)) * 0.66 + noise(vec2f(r * 2.7, f + 9.0)) * 0.26 + noise(vec2f(r * 9.0, f + 3.0)) * 0.08) * mix(0.03, 0.46 - 0.2 * f, land) - mix(0.022, 0.05, land);
        if (flat_ < high && flat_ > -0.02) {
            // Snow lies from a line that wanders, further down in the gullies, and thins out towards it.
            let gully = noise(vec2f(r * 6.0 + flat_ * 9.0, f + 21.0));
            let line = 0.15 + 0.1 * noise(vec2f(r * 1.3, f + 15.0)) + 0.1 * gully;
            let snow = floor(clamp((flat_ - line) * 14.0, 0.0, 1.0) * 3.0 + dots) / 3.0 * (0.55 + 0.35 * gully);
            let rock = mix(g.fill.rgb * vec3f(0.2, 0.25, 0.32) + g.sunlight.rgb * 0.035, g.fill.rgb * 0.8 + g.sunlight.rgb * 0.16, snow);
            c = mix(rock, g.horizon.rgb, 0.5 - 0.22 * f + 0.3 * clamp(1.0 - flat_ * 6.0, 0.0, 1.0));
        }
    }
    return c;
}
/// All that is not land: the sky, and with `sea` the sea out to where they meet.
fn beyond(eye: vec3f, way: vec3f, dots: f32, sea: bool) -> vec3f {
    if (!sea || way.z >= -0.0015) { return heavens(way, dots); }
    let far = (eye.z - g.zenith.w) / -way.z;
    let p = eye.xy + way.xy * far;
    let small = 1.0 / (1.0 + far * 0.03);
    let wave = noise(p * vec2f(0.5, 1.1) * small + g.eye.w * vec2f(0.2, 0.35)) + 0.5 * noise(p * vec2f(1.7, 3.1) * small - g.eye.w * vec2f(0.3, 0.2));
    let slant = 1.0 - clamp(-way.z, 0.0, 1.0);
    var c = mix(g.fill.rgb * vec3f(0.03, 0.12, 0.17), mix(g.horizon.rgb, g.zenith.rgb, 0.45), slant * slant * slant * 0.75);
    c *= 0.8 + 0.12 * floor(wave * 4.0 + dots);
    let glint = max(dot(reflect(way, normalize(vec3f((wave - 0.75) * 0.3, (wave - 0.6) * 0.2, 1.0))), g.sun.xyz), 0.0);
    c += g.sunlight.rgb * step(0.975, glint) * 0.55;
    return mix(c, g.horizon.rgb, 1.0 - exp(-far * 0.004));
}
