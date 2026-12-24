// What falls and what hangs in the air under an open sky, for `compose.wgsl` to lay over the finished light.

/// A cylinder round the eye: where a way out from it meets the one `r` across.
fn meets(way: vec3f, r: f32) -> vec3f { return g.eye.xyz + way * (r / max(length(way.xy), 0.05)); }
/// Whether what falls gets to a point: nothing solid there, and no roof over it.
fn under_open(p: vec3f) -> bool {
    let t = vec2i(floor(p.xy)); let o = tile_at(t);
    if (p.x < 0.0 || p.y < 0.0 || p.x >= g.out_.z || p.y >= g.out_.w || skyward(o)) { return true; }
    return p.z > high(t, 1).x - select(0.02, 0.5, o.r > 0.5 && o.g > 0.5);
}

fn weather(c_in: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f {
    var c = c_in;
    let light = g.fill.rgb + g.sunlight.rgb * 0.12 + vec3f(g.soak.y * 0.8);
    let still = g.wet.z > 0.5;
    if (g.fall.x > 0.01) {
        // Rain: straight lines on four sheets, slanted by the wind, each drop its own length.
        c = mix(c, g.fill.rgb * 0.42, (1.0 - exp(-away * 0.022 * g.fall.x)) * 0.8);
        let t = select(g.eye.w, 0.0, still);
        for (var k = 0; k < 4; k++) {
            let r = 1.4 * pow(1.9, f32(k));
            let q = meets(way, r);
            let far = distance(q, g.eye.xyz);
            if (far > away || q.z > g.eye.z + 9.0) { continue; }
            let around = atan2(way.y, way.x);
            let slant = (g.wind.x * -way.y + g.wind.y * way.x) * 0.055 / max(length(way.xy), 0.05);
            let col = (around * r - (q.z * slant)) * (34.0 - 8.0 * f32(k));
            let id = floor(col);
            let h = hash(vec2f(id, f32(k) * 17.0 + 3.0));
            if (h > g.fall.x * 0.55 + 0.06) { continue; }
            let run = q.z * 0.42 + t * (4.2 + h * 1.6) + h * 31.0;
            let drop = fract(run); let one = hash(vec2f(id + 0.5, floor(run)));
            if (one > 0.55 || drop > 0.2 + 0.2 * one || abs(fract(col) - 0.5) > 0.09 + 0.045 * f32(k)) { continue; }
            if (!under_open(q)) { continue; }
            c += light * (0.26 - 0.04 * f32(k));
        }
        // Where it lands on what is flat it jumps, for a moment.
        if (n.z > 0.85 && away < 13.0 && under_open(p + vec3f(0.0, 0.0, 0.05))) {
            let cell = floor(p.xy * 7.0);
            let beat = t * 3.4 + hash(cell) * 9.0;
            let spot = vec2f(hash(cell + floor(beat) * 1.7), hash(cell * 1.3 + floor(beat) * 2.9));
            let ring = abs(length(fract(p.xy * 7.0) - 0.2 - 0.6 * spot) - fract(beat) * 0.32);
            if (hash(cell + floor(beat)) < g.fall.x * 0.75 && ring < 0.055 && fract(beat) < 0.7) { c += light * 0.12 * (1.0 - smoothstep(6.0, 13.0, away)); }
        }
    }
    if (g.fall.y > 0.01) {
        // Snow: the same sheets, with flakes that wander.
        c = mix(c, g.fill.rgb * 0.75, (1.0 - exp(-away * 0.03 * g.fall.y)) * 0.85);
        let t = select(g.eye.w, 0.0, still);
        for (var k = 0; k < 5; k++) {
            let r = 1.1 * pow(1.75, f32(k));
            let q = meets(way, r);
            if (distance(q, g.eye.xyz) > away || q.z > g.eye.z + 9.0) { continue; }
            let around = atan2(way.y, way.x);
            let blown = (g.wind.x * -way.y + g.wind.y * way.x) / max(length(way.xy), 0.05);
            let s = 5.5 - 0.7 * f32(k);
            let at = vec2f(around * r - blown * t * 0.5 + sin(t * 0.7 + q.z * 1.3 + f32(k)) * 0.16, q.z + t * (0.75 + 0.1 * f32(k))) * s;
            let id = floor(at);
            if (hash(id + f32(k) * 13.0) > 0.08 + 0.3 * g.fall.y) { continue; }
            let to = fract(at) - vec2f(0.25 + 0.5 * hash(id + 5.0), 0.25 + 0.5 * hash(id + 9.0));
            if (max(abs(to.x), abs(to.y)) > 0.07 + 0.012 * f32(k) || !under_open(q)) { continue; }
            c = mix(c, light * 1.1 + 0.03, 0.85);
        }
    }
    return c;
}

/// What the weather leaves on open ground: snow by the cell, the ground dark and wet where it has gone, rime. `n` leans with the
/// snow's own lie; `gloss` is how much of it shines, 0 to 1.
struct Lies { rgb: vec3f, gloss: f32, lean: vec2f }
/// How deep snow lies on a texel, with its torn edge: more torn when it is wet through, with holes in it and crumbs before it.
fn heaped(q: vec2f, s: vec3f, up: f32) -> f32 {
    let torn = (noise(q * 0.31) - 0.5) * (0.16 + 0.16 * s.y) + (hash(q) - 0.5) * (0.05 + 0.12 * s.y);
    return s.x * mix(0.35, 1.0, up) + torn * smoothstep(0.0, 0.05, s.x) * (1.0 - smoothstep(0.25, 0.6, s.x));
}
/// Loose, it is ice full of air, and throws nearly everything back. Water and feet drive the air out.
fn snowy(s: vec3f) -> vec3f {
    let ice = to_linear(textureLoad(ground, vec2i(ICE * 3, i32(CELLS) * MAP), 0).rgb);
    return mix(vec3f(0.83, 0.87, 0.92), mix(ice, vec3f(0.42, 0.47, 0.54), 0.5), clamp(0.2 * s.y + 0.15 * s.z + 0.6 * smoothstep(0.7, 0.95, s.z), 0.0, 1.0));
}
/// The same as `lies` on what somebody built, in short: the dungeon is drawn by the program this is in, and has to pay for it.
/// `out_`: which way it faces. `under`: how far a point of a wall is below its open top, whose snow hangs over the edge a little.
fn lies_built(rgb: vec3f, p: vec3f, out_: vec3f, under: f32) -> Lies {
    // Under a roof there is none, whatever lies on the wall: that goes by what is before the face.
    let to = p + out_ * 0.02; var c = cell_at(vec2i(floor(to.xy)));
    if (!c.solid && c.ceil < 90.0 && to.z < c.ceil + 0.1) { return Lies(rgb, 0.0, vec2f(0.0)); }
    // What hangs over an edge lies on the wall, a little way in.
    let up = select(0.4, 1.0, out_.z > 0.5); let hung = under < 0.4;
    let by = select(to.xy, p.xy - out_.xy * 0.2, hung);
    if (hung) { c = cell_at(vec2i(floor(by))); }
    let q = floor(by * 16.0); let at = (q + 0.5) / 16.0;
    // The cells under a roof are the floor's, and what lies on it has others. Rock and walls have their own.
    var s = vec3f(0.0);
    if (c.solid || c.ceil > 90.0) { s = snow_in(at); } else { s = roof_snow(at); }
    let deep = heaped(select(q, vec2f(q.x + q.y, 3.0), hung), s, 1.0);
    if (hung && floor(under * 16.0) / 16.0 < 0.4 * deep - 0.03) { return Lies(snowy(s), 0.0, vec2f(0.0)); }
    // It lies on top of things, and a wall has only the wet of it.
    if (up > 0.5 && deep > 0.07) { return Lies(snowy(s), 0.7 * smoothstep(0.7, 0.95, s.z), vec2f(0.0)); }
    let damp = floor(max(g.soak.x, s.y) * up * 4.0 + 0.5) / 4.0;
    return Lies(rgb * (1.0 - 0.45 * damp), 0.36 * damp, vec2f(0.0));
}
/// Leaves as they lie: `HUES` in tuning.rs.
const LEAVES = array<vec3f, 4>(vec3f(0.202, 0.216, 0.054), vec3f(0.287, 0.093, 0.019), vec3f(0.617, 0.352, 0.034), vec3f(0.238, 0.042, 0.018));
/// `before`: a little way out from the face. A wall lies just where two tiles meet, and which one `p` is in would be chance.
fn lies(rgb: vec3f, p: vec3f, before: vec3f, up: f32) -> Lies {
    var o = Lies(rgb, 0.0, vec2f(0.0));
    if (!under_open(before)) { return o; }
    // Out in the open over a tile with a roof is on top of it.
    let here = tile_at(vec2i(floor(before.xy))); let roofed = here.r < 0.5 && !skyward(here);
    let q = floor(p.xy * 16.0); let at = (q + 0.5) / 16.0; let broad = noise(q * 0.2);
    // The next texel towards the eye: where snow ends there, one sees its side; where it begins behind bare ground, the ground is in its shade.
    let to = round(normalize(g.eye.xy - p.xy + vec2f(1e-4, 0.0)));
    // All the places snow is asked for at, from one place in here (`written_out` in lib.rs says why): this one, the next, and
    // round about, for how it leans.
    var s = vec3f(0.0); var deep = 0.0; var next = 0.0; var lean = vec2f(0.0);
    for (var k = 0; k < 6; k++) {
        if (k == 1 && (up <= 0.5 || s.x <= 0.0)) { continue; }
        if (k == 2 && deep <= 0.07) { break; }
        let r = q + select(vec2f(0.0), select(-to, to, deep > 0.07), k == 1);
        let way = select(vec2f(0.0), select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), k < 4) * (f32(k % 2) * 2.0 - 1.0), k > 1);
        var there = vec3f(0.0);
        if (roofed) { there = roof_snow((r + 0.5) / 16.0 + way * 0.2); } else { there = snow_in((r + 0.5) / 16.0 + way * 0.2); }
        if (k > 1) { lean -= way * there.x; continue; }
        let d = heaped(r, there, up);
        if (k == 0) { s = there; deep = d; } else { next = d; }
    }
    if (deep > 0.07) {
        o.rgb = snowy(s) * (0.95 + 0.07 * broad - 0.07 * s.z * step(0.7, hash(q + 5.0)));
        if (up > 0.5 && next <= 0.07) { o.rgb *= vec3f(0.55, 0.66, 0.84); }
        // Loose or wet it does not shine: what gets in comes out again somewhere near. Only a crust does.
        o.gloss = 0.07 * s.y + 0.7 * smoothstep(0.7, 0.95, s.z);
        o.lean = lean * mix(1.8, 0.9, smoothstep(0.1, 0.3, deep));
        return o;
    }
    // What holds water is dark and shines, and most where the snow has just gone.
    let damp = floor(clamp(max(g.soak.x, s.y) * up * (0.75 + 0.5 * broad), 0.0, 1.0) * 4.0 + 0.5) / 4.0;
    o.gloss = 0.36 * damp;
    if (up > 0.5) {
        // Leaves lie one by one, thicker or thinner, and not all of a colour: `on_open` in pools.rs says how many and whose.
        let v = textureLoad(ground, vec2i(floor((at + 0.3 * (vec2f(hash(q + 1.0), hash(q + 2.0)) - 0.5)) * CELLS)), 0);
        let k = i32(v.g * 255.0 + 0.5);
        if (v.r == 0.0 && k < 16 && hash(q + 7.0) < f32(k & 3) * 0.3) { o.rgb = LEAVES[i32(v.a * 255.0 + 0.5) & 3] * (0.45 + 0.75 * hash(floor(q * 0.5) + 4.0)); o.gloss *= 0.5; }
    }
    o.rgb *= (1.0 - 0.45 * damp) * select(1.0, 0.6, next > 0.07);
    let rime = g.soak.z * (1.0 - hearth(at)) * up * step(0.35, hash(q + 3.0) * 0.6 + 0.6 * broad) * 0.3;
    o.rgb = mix(o.rgb, vec3f(0.50, 0.58, 0.68), rime);
    return o;
}
