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
/// The level the shade of all leaves is laid on, how low a sun may stand for that, how high over the ground a crown begins, and the row where the
/// picture of it is: crowns.rs.
const PLANE: f32 = 4.0;
const LOWEST: f32 = 0.2;
const UNDER: f32 = 1.7;
const SHADES: i32 = 1777;
/// Whether a leaf hangs between a point and the light: one bit for each lump of the level. What is within a crown has its own shade
/// already (`tree.rs`).
fn crowns(p: vec3f, to: vec3f) -> f32 {
    if (p.z > high(vec2i(floor(p.xy)), 0).x + UNDER) { return 1.0; }
    // As high as so many eighths: from one picture to the next a height is not known more finely than that.
    let at = p.xy + to.xy * ((PLANE - round(p.z * 8.0) / 8.0) / max(to.z, LOWEST));
    // Sample behind the drift of a crown in the same gust that bends its boughs.
    let l = vec2i(floor((at - blows_at(at) * 0.02) * 16.0));
    if (any(l < vec2i(0)) || any(l >= vec2i(g.out_.zw) * 16)) { return 1.0; }
    let four = vec4u(round(textureLoad(ground, vec2i(l.x >> 2u, SHADES + (l.y >> 3u)), 0) * 255.0));
    let bit = u32((l.y & 1) * 4 + (l.x & 3));
    return 1.0 - f32((four[u32(l.y & 7) >> 1u] >> bit) & 1u);
}
/// Whether the sun gets to a point past stone and roofs: over the tops of what is solid, and not through a roof. Nothing round a tile stands higher than the
/// cone that opens upwards from it, so a ray that is over its foot has that much way to go before anything could be in it.
fn past_stone(at: vec3f, to: vec3f) -> f32 {
    let p = outside(at);
    var t = vec2i(floor(p.xy));
    // Under a roof, light only comes in at the side: how high the roof is, or far up where there is none.
    var roof = 1000.0;
    let here = tile_at(t);
    if (here.r < 0.5 && !skyward(here)) {
        roof = high(t, 0).y;
        // The end of a wall runs up into the roof, where it is dark. Over that is the open.
        if (p.z >= roof) { if (p.z < roof + 0.1) { return 0.0; } roof = 1000.0; }
    }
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
        let left = roof; roof = 1000.0;
        if (z > g.moon.w && left > 999.0) { return 1.0; }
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
        // Between a roof and the wall that holds it nothing gets through, though rain has worn that down outside: so far, says `crown` in level.rs.
        if (o.r > 0.5) { if ((!clear_of(o, z) && z < top_of(t, o)) || left <= high(t, 1).x + 1.1) { return 0.0; } continue; }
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
const MOON_FACE: f32 = 48.0;
/// Charge in the north, in two belts, one behind the other: over each place as much light as there is of it, green below where the air is
/// thick and violet above.
fn curtains(way: vec3f, dots: f32) -> vec3f {
    let along = atan2(way.x, -way.y) / 3.4 + 0.5;
    var c = vec3f(0.0);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        // The one behind is further off: it hangs lower, and more of it goes into the same piece of sky.
        let at = (along - 0.5) * (1.0 + 0.5 * f) + 0.5;
        if (at <= 0.0 || at >= 1.0) { continue; }
        let q = up_there(STARS_AT + clamp(i32(at * 256.0 + dots - 0.5), 0, 255), 120 + k);
        let h = (way.z - (0.08 + (0.34 - 0.16 * f) * q.g)) * (2.4 + 1.2 * f);
        if (h <= 0.0 || q.r <= 0.0) { continue; }
        let much = stepped(min(q.r * 1.7, 1.0) * exp(-h * (4.6 - 2.8 * q.r)) * smoothstep(0.0, 0.05, h), 7.0, dots) * min(at * 12.0, 1.0) * min((1.0 - at) * 12.0, 1.0);
        c += mix(vec3f(0.10, 0.85, 0.42), vec3f(0.42, 0.16, 0.85), stepped(clamp(h * 1.5, 0.0, 1.0), 4.0, dots)) * much * (1.0 - 0.35 * f);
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
/// The moon: a ball of stone, lit from where the sun is. `under`: the sky there without stars, for it stands before them.
fn moon(under: vec3f, way: vec3f) -> vec3f {
    let to = g.moon.xyz;
    let right = normalize(cross(to, vec3f(0.0, 0.0, 1.0))); let up = cross(right, to);
    // How far off its middle, in halves of it.
    let p = vec2f(dot(way, right), dot(way, up)) / 0.0447;
    let off = dot(p, p);
    if (off >= 1.0) { return under; }
    let t = up_there(clamp(i32((p.x * 0.5 + 0.5) * MOON_FACE), 0, 47), clamp(i32((0.5 - p.y * 0.5) * MOON_FACE), 0, 47));
    let lean = (t.rg - 0.5) * vec2f(1.6, -1.6);
    let n = normalize(right * (p.x + lean.x) + up * (p.y + lean.y) - to * sqrt(1.0 - off));
    // The sun is so much further that it is only a way: behind it when it is new, behind us when it is full.
    let age = up_there(STARS_AT + 32, 122).r * 2.0 - 1.0;
    let aside = g.disc.xyz - to * dot(g.disc.xyz, to);
    let sun = to * age + aside / max(length(aside), 0.001) * sqrt(max(1.0 - age * age, 0.0));
    let lit = smoothstep(0.0, 0.35, dot(n, sun));
    let stone = mix(vec3f(0.86, 0.93, 1.05), vec3f(1.1, 0.24, 0.12), g.omens.x) * (0.35 + 1.15 * t.b);
    // What is dark of it has a little light from the land.
    return under + stone * (lit * (0.35 + 0.65 * step(0.1, g.fill.w)) + 0.02);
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
        let wide = g.right.w / g.size.x * finer() * select(1.1, 2.2, from_.w < 0.0 && s > 0.9);
        if (off < wide) { c += mix(vec3f(0.45, 0.62, 1.0), select(vec3f(1.0, 0.98, 0.92), vec3f(1.6, 1.0, 0.5), from_.w < 0.0), s) * stepped(s * s, 6.0, dots) * abs(from_.w) * 1.6; }
    }
    return c;
}
/// The sky in a direction. Mountains are not in it: they are rock and stand on the ground (`afar`).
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
    if (m > 0.9990) { c = moon(c, way); }
    else if (g.fill.w > 0.01 && way.z > 0.0) { c += (faint(thick(way, dots)) + stars(way)) * g.fill.w * smoothstep(0.02, 0.2, way.z); }
    if (g.fill.w > 0.01 && way.z > 0.0) { c += streaks(way, dots); }
    if (g.omens.y > 0.01 && to.y < 0.3) { c += curtains(way, dots) * g.omens.y; }
    // Round the sun, and along the edge of the world on its side of it.
    let glow = tint(GLOW, b);
    let halo = max(pow(max(s, 0.0), 18.0), pow(sunward, 4.0) * exp(-up * 7.0) * 0.8) * clamp(glow.a, 0.0, 1.0);
    c = mix(c, glow.rgb, stepped(halo, 7.0, dots) * 0.85);
    if (s > 0.9988) { c = vec3f(5.0, 4.2, 2.9); }
    c = showers(way, clouded(way, c, b, dots), b, dots);
    if (g.omens.w > 0.01) { c = bow(c, way, dots); }
    return c;
}
/// Sixteen trains of waves, one for every way the wind may blow, long and short by turns: how fast each climbs, in turns of a circle by the tile,
/// east and south; and how far it comes on while the gusts go one on. On deep water a wave goes as fast as the root of its length, so the long
/// ones overtake the short. All of them are whole tenths, for the way of the gusts begins again after ten rounds.
const RUNS_X = array<vec4f, 4>(vec4f(0.483, 1.873, 3.418, 0.376), vec4f(0.000, -0.962, -2.777, -1.116), vec4f(-0.524, -1.707, -3.702, -0.343), vec4f(-0.000, 0.859, 2.962, 1.018));
const RUNS_Y = array<vec4f, 4>(vec4f(0.000, 0.776, 3.418, 0.907), vec4f(0.598, 2.322, 2.777, 0.462), vec4f(0.000, -0.707, -3.702, -0.829), vec4f(-0.661, -2.073, -2.962, -0.422));
const RUNS_ON = array<vec4f, 4>(vec4f(1.6, 3.2, 4.9, 2.2), vec4f(1.7, 3.5, 4.4, 2.5), vec4f(1.6, 3.0, 5.1, 2.1), vec4f(1.8, 3.3, 4.6, 2.3));
/// How steep a train is once the wind has raised it as high as it can.
const STEEP: f32 = 0.2;
/// The face of the sea at a point: how it leans, east and south, and how rough it is by what is too fine to be seen from there.
/// `wide`: what a pixel covers of it along the look and across it, in tiles.
/// Wind drags on water and raises the waves that go its way, and none that run against it. It can only push a wave that is slower than itself, and
/// a long wave is a fast one: so a breath makes ripples, a storm makes hills with ripples on them, and in a calm there is nothing. A wind that
/// turns does not turn the waves, it lets them lie down and raises others. They come on with its gusts, and stand still when nothing blows.
fn swell(p: vec2f, along: vec2f, wide: vec2f) -> vec3f {
    if (g.wind.z < 0.01) { return vec3f(0.0); }
    let to = g.wind.xy / g.wind.z;
    // Under a gust the sea is rougher than beside it. Far out many gusts lie in one pixel.
    let blow = mix(g.wind.z, length(blows_at(p)), exp(-0.06 * wide.x * wide.x));
    var o = vec3f(0.0);
    for (var k = 0; k < 4; k++) {
        let x = RUNS_X[k]; let y = RUNS_Y[k]; let long2 = x * x + y * y; let long = sqrt(long2);
        let with_it = max((x * to.x + y * to.y) / long, vec4f(0.0));
        let high = STEEP * with_it * with_it * smoothstep(vec4f(0.3), vec4f(1.2), blow * sqrt(long / 9.8));
        // What a pixel holds whole crests and troughs of is as good as level there, and only rough.
        let a = (x * along.x + y * along.y) * wide.x; let b = (y * along.x - x * along.y) * wide.y;
        let seen = high * exp(-0.18 * (a * a + b * b));
        let s = x * p.x + y * p.y - RUNS_ON[k] * g.wind.w;
        let lean = seen * cos(s) / long;
        o += vec3f(dot(lean, x), dot(lean, y), 0.5 * (dot(high, high) - dot(seen, seen)));
    }
    return o;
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
    // A pixel is as wide as it is far, and the flatter one looks the longer it lies on the water.
    let flat_ = max(length(way.xy), 0.001);
    let wide = far * 2.0 * g.right.w / g.size.x;
    let on = swell(p, way.xy / flat_, vec2f(wide / -way.z, wide));
    let n = normalize(vec3f(-on.xy, 1.0));
    // What leans to the eye shows the deep, and what leans away has the sky in it.
    let slant = 1.0 - clamp(-dot(way, n), 0.0, 1.0);
    let light = clamp(slant * slant * slant * slant * (0.75 - 1.5 * on.z), 0.0, 1.0);
    var c = mix(tint(SEA_DEEP, b).rgb, tint(SEA_LIGHT, b).rgb, stepped(light, 9.0, dots));
    // The sun is one bright spot on level water, and the rougher that is the wider it is strewn.
    let glint = max(dot(reflect(way, n), g.sun.xyz), 0.0);
    c += g.sunlight.rgb * stepped(exp((glint - 1.0) / (0.008 + 2.0 * on.z)), 4.0, dots) * 0.55;
    return mix(c, tint(SKY_LOW, b).rgb, (1.0 - exp(-far * 0.004)) * 0.7);
}
