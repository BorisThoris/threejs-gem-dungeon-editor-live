// Shadows underfoot, particles, haze, beams, warnings on the ground: one instanced draw over the lit scene.
// t1: shape, t2: light
// `tuning::billows` owns these; a test in billows.rs holds them to it.
const PARTS: vec2f = vec2f(0.4, 1.4);
struct In {
    @location(0) pos: vec3f, @location(1) ext: vec2f, // half size in units
    @location(2) p: vec4f,     // by kind
    @location(3) color: vec4f,
    @location(4) meta_: vec4u, // kind; flags: 1 takes the light of the place, 2 painted on the ground; gain / 16; opacity
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) at: vec2f, @location(1) @interpolate(flat, either) pos: vec3f,
    @location(2) @interpolate(flat, either) p: vec4f, @location(3) @interpolate(flat, either) color: vec4f,
    @location(4) @interpolate(flat, either) meta_: vec4u, @location(5) z: f32,
    @location(6) @interpolate(flat, either) lit_from: vec3f, // a billow alone: which way light comes to it
}
/// Kinds that lie on a level plane; the rest face the eye.
fn soft(kind: u32) -> bool { return kind == 3u || kind == 6u || kind == 11u; }
fn level(kind: u32) -> bool { return kind == 1u || kind == 2u || kind == 4u || kind == 5u || kind == 9u || kind == 10u || kind == 12u; }

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    let c = corner(i) * 2.0 - 1.0;
    let kind = v.meta_.x;
    var at = v.pos;
    var ext = v.ext;
    o.at = c * ext;
    if (level(kind)) { at += vec3f(c * ext, 0.0); } else {
        // Never less than a speck, however far.
        let z = dot(v.pos - g.eye.xyz, g.fwd.xyz);
        ext = max(ext, vec2f(z * g.right.w / g.size.x * 1.05 * speck_wide()));
        // Sparks and motes stay specks however near: two of the game's pixels across at most. What lives (p.y) is as large as it is.
        if (kind == 0u && v.p.y < 0.5) { ext = min(ext, vec2f(z * g.right.w / g.size.x * 2.0 * finer())); }
        at += g.right.xyz * c.x * ext.x - g.up.xyz * c.y * ext.y;
    }
    o.clip = place(at);
    if ((v.meta_.y & 2u) != 0u) { o.clip = vec4f(c.x, -c.y, 0.0, 1.0); }
    // Soft things and beams find their own depth.
    if (soft(kind)) { o.clip.z = 0.0; }
    if (kind == 11u && distance(g.eye.xyz, v.pos) < v.p.x * 1.7) { o.clip = vec4f(c.x, -c.y, 0.0, 1.0); }
    if (kind == 3u && distance(g.eye.xyz, v.pos) < ext.x * 1.6) { o.clip = vec4f(c.x, -c.y, 0.0, 1.0); }
    o.z = dot(at - g.eye.xyz, g.fwd.xyz);
    let up = fract(v.p.w * 0.25) * 4.0 - 2.0; let aside = sqrt(max(1.0 - up * up, 0.0));
    o.lit_from = vec3f(cos(v.p.z) * aside, sin(v.p.z) * aside, up);
    o.pos = v.pos; o.p = v.p; o.color = v.color; o.meta_ = v.meta_;
    return o;
}
fn gap(a: f32, b: f32) -> f32 { let d = fract((a - b) / TAU + 0.5) - 0.5; return abs(d) * TAU; }

@fragment fn fs(m: Mid) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let light = light_at(px).rgb * g.out_.y;
    let far = far_of(textureLoad(t1, px, 0));
    let time = g.eye.w;
    let way = ray(m.clip.xy);
    // On the ground: where this pixel lands from the centre, to the nearest texel.
    var spot = m.pos.xy + m.at;
    if ((m.meta_.y & 2u) != 0u) {
        let hit = g.eye.xyz + way * far;
        if (normal_of(textureLoad(t1, px, 0)).z < 0.35 || abs(hit.z - m.pos.z) > 1.0) { discard; }
        spot = hit.xy;
    }
    let q = (floor(spot * PPU) + 0.5) / PPU - m.pos.xy;
    // Fixed to the ground for what lies there, to the picture for what hangs in the air.
    let dots = bayer(select(vec2i(floor(spot * PPU)), px, soft(m.meta_.x)));
    let d = length(q);
    var a = 0.0;            // coverage
    var add = 1.0;          // 1 glows, 0 covers
    var own = 1.0;          // light and dark of its own
    let p = m.p;
    switch m.meta_.x {
        case 0u: { a = 1.0; add = p.x; }                                       // a square; p.x: how much it glows; p.y: 1 if it lives
        case 1u: {                                                             // shadow underfoot: p.x radius
            a = clamp(1.25 - d / p.x * 1.25, 0.0, 1.0);
            a = floor(a * 4.0 + dots) / 4.0; add = 0.0;
        }
        case 2u: {                                                             // a struck zone: p inner, outer, progress
            if (d > p.x && d < p.y) {
                let edge = min(select(9.0, d - p.x, p.x > 0.0), p.y - d);
                let hatch = select(0.0, 1.0, fract((q.x + q.y) * 0.9 - time * 0.4) < 0.16);
                let filled = select((d < p.y * p.z), ((p.y - d) < (p.y - p.x) * p.z), (p.x > 0.0));
                a = 0.10 + 0.16 * hatch + 0.3 * select(0.0, 1.0, filled) * (0.6 + 0.4 * dots) + select(0.0, 0.8, edge < 0.1);
                add = 0.3;
            }
        }
        case 3u: {                                                             // a watcher's beam in dusty air: p angle, half, range, height
            let v = way;
            let from_ = m.pos - vec3f(cos(p.x), sin(p.x), 0.0) * p.z * 0.5;
            // The stretch of this ray inside the ball around the beam.
            let o = g.eye.xyz - m.pos;
            let b = dot(o, v) / dot(v, v); let c = (dot(o, o) - p.z * p.z * 0.3) / dot(v, v);
            let h = b * b - c;
            if (h > 0.0) {
                let s0 = max(-b - sqrt(h), 0.05); let s1 = min(-b + sqrt(h), far);
                let n = 14;
                for (var k = 0; k < n; k++) {
                    let s = mix(s0, s1, (f32(k) + dots) / f32(n));
                    let w = g.eye.xyz + v * s - from_;
                    let r = length(w.xy);
                    if (s1 <= s0 || r > p.z || r < 0.2) { continue; }
                    let off = gap(atan2(w.y, w.x), p.x) / p.y;
                    let thick = 0.06 + r * 0.16;
                    let drop = abs(w.z + r * 0.09) / thick;
                    if (off < 1.0 && drop < 1.0) {
                        let dust = 0.45 + 0.9 * noise(w.xy * 2.6 + vec2f(time * 0.3, w.z * 5.0 - time * 0.2));
                        let body = (1.0 - off * off) * (1.0 - drop * drop) * (1.0 - r / p.z) * dust;
                        if (body > 0.02) { a += body * reach(from_ + w, from_ + vec3f(cos(p.x), sin(p.x), 0.0) * 0.1, 9.0); }
                    }
                }
                a *= max(s1 - s0, 0.0) / f32(n) * 0.9;
            }
        }
        case 4u: {                                                             // a sweep: p angle of the edge, how far it trails, outer, inner
            let behind = (fract((p.x - atan2(q.y, q.x)) * sign(p.y) / TAU + 1.0)) * TAU;
            let s = abs(p.y);
            if (behind < s && d < p.z && d > p.w) { let tail = 1.0 - behind / s; a = floor(tail * tail * 4.0 + dots) / 4.0; }
        }
        case 5u: {                                                             // a bar on the ground: p angle, from, to, half width
            let dir = vec2f(cos(p.x), sin(p.x));
            let u = dot(q, dir); let v = abs(dot(q, vec2f(-dir.y, dir.x)));
            if (u > p.y && u < p.z && v < p.w) { a = select(0.2 + 0.25 * select(0.0, 1.0, fract(u * 1.6 - time * 1.2) < 0.4), 0.8, p.w - v < 0.06); }
        }
        case 6u: {                                                             // haze around a flame
            let k = clamp(1.0 - length(m.at / p.xy), 0.0, 1.0);
            a = floor(k * k * k * 12.0 + dots) / 12.0;
            a *= clamp((far - m.z) / (p.x * 0.6) + 0.6, 0.0, 1.0);
        }
        case 7u: {                                                             // a glint: four thin arms; p.x size in texels
            let c = floor(m.at * PPU) + 0.5; let r = p.x;
            let arm = select(0.0, 1.0, (abs(c.x) < 0.6 && abs(c.y) < r) || (abs(c.y) < 0.6 && abs(c.x) < r));
            a = arm * (1.0 - (abs(c.x) + abs(c.y)) / (r + 1.5)) + select(0.0, 0.5, max(abs(c.x), abs(c.y)) < 1.6 && r > 3.0);
        }
        case 11u: {                                                            // a billow of smoke: p radius, what its middle takes, way to the light, how high that is + 4 * a number of its own
            // The same way through it as `Billow::hides`, and as much is gone.
            let long = length(way); let to = way / long;
            let o = m.pos - g.eye.xyz;
            let mid = dot(o, to); let r = p.x;
            let e = 1.0 - (dot(o, o) - mid * mid) / (r * r);
            let end = select(far, g.fwd.w, far <= 0.0) * long;
            if (e > 0.0) {
                let h = r * sqrt(e);
                let u0 = max(mid - h, 0.0) - mid; let u1 = min(mid + h, end) - mid;
                if (u1 > u0) {
                    let through = p.y * (e * (u1 - u0) - (u1 * u1 * u1 - u0 * u0 * u0) / (3.0 * r * r)) * smoothstep(PARTS.x, PARTS.y, clamp(mid, 0.0, end));
                    // It rolls: what the eye meets of it is a face with hollows, which turn slowly as it goes up.
                    let q = (to * (mid - h * 0.7) - o) / r;
                    let one = floor(p.w * 0.25); let t = time * 0.35;
                    let roll = noise(q.xy * 1.7 + vec2f(one * 7.3 + q.z * 1.9, one * 3.1 - q.z * 1.3 - t));
                    // And small ones within the large ones.
                    let fine = sin(q.x * 9.0 + roll * 7.0 - q.z * 6.0) * sin(q.y * 8.0 + roll * 5.0 - t * 2.0);
                    let much = roll * 0.8 + 0.1 + fine * 0.13;
                    // Its edge is torn where a hollow comes to it.
                    let thin = smoothstep(0.0, 0.4, e - 0.6 * (1.0 - much));
                    a = 1.0 - exp(-through * (0.35 + 1.3 * much) * (0.2 + 0.8 * thin));
                    // Dark, never blind: nothing within reach of a blade is hidden, and little of what stands a step beyond it.
                    a = min(a, mix(0.34 * smoothstep(0.8, 3.0, end), 0.95, smoothstep(2.4, 4.6, end)));
                    a = floor(a * 32.0 + dots) / 32.0;
                    let n = normalize(q + (much - 0.5) * vec3f(0.9, -0.7, 0.8));
                    let toward = clamp(dot(n, m.lit_from) * 0.6 + 0.4, 0.0, 1.0);
                    own = (0.16 + 1.25 * toward * toward) * (0.35 + 1.3 * much);
                }
            }
            add = 0.0;
        }
        case 10u: {                                                            // the mark of a sole: p way it points, its length, the grains it has (`tread::Print::sole`)
            let dir = vec2f(cos(p.x), sin(p.x));
            let at = vec2i(floor(vec2f(dot(q, dir), dot(q, vec2f(-dir.y, dir.x))) / p.y * 8.0 + vec2f(4.0, 3.0)));
            if (all(at >= vec2i(0)) && at.x < 8 && at.y < 6) {
                let row = u32(select(p.z, p.w, at.y > 2));
                a = f32((row >> u32(at.y % 3 * 8 + at.x)) & 1u);
            }
            add = 0.0;
        }
        case 12u: {                                                            // shadow under something long: p way it points, half its length, half its width
            let dir = vec2f(cos(p.x), sin(p.x));
            let e = vec2f(dot(q, dir) / p.y, dot(q, vec2f(-dir.y, dir.x)) / p.z); let e2 = e * e;
            // Nearer to a box than to an egg.
            a = clamp(2.4 - sqrt(sqrt(dot(e2, e2))) * 2.4, 0.0, 1.0);
            a = floor(a * 4.0 + dots) / 4.0; add = 0.0;
        }
        default: {                                                             // 9: a thin ring: p radius, width, fraction drawn
            let turn = fract((atan2(q.y, q.x) + TAU * 0.25) / TAU);
            if (abs(d - p.x) < p.y && turn <= p.z) { a = 1.0; }
        }
    }
    a *= f32(m.meta_.w) / 255.0;
    if (a <= 0.004) { discard; }
    let at = g.eye.xyz + way * m.z;
    // In the air, not in front of it.
    if ((m.meta_.y & 2u) == 0u) { a *= gets_here(at); }
    var c = to_linear(m.color.rgb) * f32(m.meta_.z) / 16.0 * own;
    if ((m.meta_.y & 1u) != 0u) {
        // Motes in the beam catch it, whatever lies behind them.
        c *= min(light, vec3f(0.9)) + g.amb.rgb * 0.6 + select(0.0, 1.0, m.meta_.x == 0u) * vec3f(1.0, 0.7, 0.4) * beam(normalize(way)) * g.hand_color[0].a * 2.2 / (1.0 + m.z * 0.25);
    }
    if (g.wet.x > 0.5) { a *= 0.15; }
    return vec4f(c * a / g.out_.y, clamp(a * (1.0 - add), 0.0, 1.0));
}
