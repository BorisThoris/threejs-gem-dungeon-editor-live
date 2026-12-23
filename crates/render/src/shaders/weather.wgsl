// What falls and what hangs in the air under an open sky, for `compose.wgsl` to lay over the finished light.

/// A cylinder round the eye: where a way out from it meets the one `r` across.
fn meets(way: vec3f, r: f32) -> vec3f { return g.eye.xyz + way * (r / max(length(way.xy), 0.05)); }
/// Whether what falls gets to a point: nothing solid there, and no roof over it.
fn under_open(p: vec3f) -> bool {
    let o = tile_at(vec2i(floor(p.xy)));
    if (p.x < 0.0 || p.y < 0.0 || p.x >= g.out_.z || p.y >= g.out_.w) { return true; }
    return select(o.b > 0.99, p.z > o.a * 8.0 - 2.0, o.r > 0.5) || (o.r <= 0.5 && o.b < 0.99 && p.z > o.a * 8.0 - 2.0);
}

fn weather(c_in: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f {
    var c = c_in;
    let light = g.fill.rgb + g.sunlight.rgb * 0.12 + vec3f(g.soak.y * 0.8);
    let still = g.wet.z > 0.5;
    if (g.fall.z > 0.01) {
        // Mist lies low and drifts: thick over water and hollows, thin on the hills.
        var thick = 0.0;
        let end = min(away, 42.0);
        for (var k = 0; k < 5; k++) {
            let q = g.eye.xyz + way * end * (f32(k) + bayer(px)) / 5.0;
            let low = exp(-max(q.z - 0.2, 0.0) * 0.7);
            thick += low * (0.25 + 1.5 * noise(q.xy * 0.22 - g.wind.xy * 0.02 * g.wind.w));
        }
        let much = 1.0 - exp(-thick / 5.0 * end * 0.085 * g.fall.z);
        c = mix(c, mix(g.horizon.rgb, g.fill.rgb, 0.5) * 0.9, floor(much * 14.0 + bayer(px)) / 14.0 * 0.92);
    }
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

/// What lies on open ground: snow, first in the hollows between the pixels, or a wet shine. `gloss` is how much it shines.
struct Lies { rgb: vec3f, gloss: f32 }
fn lies(rgb: vec3f, p: vec3f, up: f32) -> Lies {
    if (g.fall.w < 0.01 && g.soak.x < 0.01 && g.soak.z < 0.01) { return Lies(rgb, 0.0); }
    let o = tile_at(vec2i(floor(p.xy)));
    if (o.r <= 0.5 && o.b < 0.99 && p.z < o.b * 8.0) { return Lies(rgb, 0.0); }
    let q = floor(p.xy * 16.0);
    let cold = 1.0 - hearth(p.xy);
    let deep = g.fall.w * cold * 1.35 - 0.35 * noise(q * 0.09) - 0.25 * hash(q);
    if (deep * up > 0.12) { return Lies(vec3f(0.66, 0.72, 0.82) * (0.88 + 0.12 * noise(q * 0.2)), 0.0); }
    let rime = g.soak.z * cold * up * step(0.35, hash(q + 3.0) * 0.6 + 0.6 * noise(q * 0.13)) * 0.55;
    return Lies(mix(rgb * (1.0 - 0.35 * g.soak.x), vec3f(0.50, 0.58, 0.68), rime), 0.0);
}
