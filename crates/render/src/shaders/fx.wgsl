// Shadows underfoot, particles, haze, beams, warnings on the ground: one instanced draw over the lit scene.
// t1: shape, t2: light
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
}
/// Kinds that lie on a level plane; the rest face the eye.
fn level(kind: u32) -> bool { return kind == 1u || kind == 2u || kind == 4u || kind == 5u || kind == 9u || kind == 10u; }

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    let c = corner(i) * 2.0 - 1.0;
    let kind = v.meta_.x;
    var at = v.pos;
    var ext = v.ext;
    o.at = c * ext;
    if (level(kind)) { at += vec3f(c * ext, 0.0); } else {
        // Never less than a pixel, however far.
        let z = dot(v.pos - g.eye.xyz, g.fwd.xyz);
        ext = max(ext, vec2f(z * g.right.w / g.size.x * 1.05));
        // Sparks and motes stay specks however near: two pixels across at most.
        if (kind == 0u) { ext = min(ext, vec2f(z * g.right.w / g.size.x * 2.0)); }
        at += g.right.xyz * c.x * ext.x - g.up.xyz * c.y * ext.y;
    }
    o.clip = place(at);
    if ((v.meta_.y & 2u) != 0u) { o.clip = vec4f(c.x, -c.y, 0.0, 1.0); }
    // Soft things and beams find their own depth.
    if (kind == 3u || kind == 6u || kind == 8u || kind == 11u) { o.clip.z = 0.0; }
    if ((kind == 3u || kind == 11u) && distance(g.eye.xyz, v.pos) < ext.x * 1.6) { o.clip = vec4f(c.x, -c.y, 0.0, 1.0); }
    o.z = dot(at - g.eye.xyz, g.fwd.xyz);
    o.pos = v.pos; o.p = v.p; o.color = v.color; o.meta_ = v.meta_;
    return o;
}
/// What is left of a stretch of a ray where a + b s is not above 0.
fn within(s: vec2f, a: f32, b: f32) -> vec2f {
    if (abs(b) < 1e-5) { return select(s, vec2f(1.0, 0.0), a > 0.0); }
    return select(vec2f(max(s.x, -a / b), s.y), vec2f(s.x, min(s.y, -a / b)), b > 0.0);
}
fn gap(a: f32, b: f32) -> f32 { let d = fract((a - b) / TAU + 0.5) - 0.5; return abs(d) * TAU; }

@fragment fn fs(m: Mid) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let light = textureLoad(t2, px, 0).rgb * g.out_.y;
    let far = far_of(textureLoad(t1, px, 0));
    let time = g.eye.w;
    let screen_dots = bayer(px);
    // On the ground: where this pixel lands from the centre, to the nearest texel.
    var spot = m.pos.xy + m.at;
    if ((m.meta_.y & 2u) != 0u) {
        let hit = g.eye.xyz + ray(m.clip.xy) * far;
        if (normal_of(textureLoad(t1, px, 0)).z < 0.35 || abs(hit.z - m.pos.z) > 1.0) { discard; }
        spot = hit.xy;
    }
    let q = (floor(spot * PPU) + 0.5) / PPU - m.pos.xy;
    let dots = bayer(vec2i(floor(spot * PPU)));
    let d = length(q);
    var a = 0.0;            // coverage
    var add = 1.0;          // 1 glows, 0 covers
    let p = m.p;
    switch m.meta_.x {
        case 0u: { a = 1.0; add = p.x; }                                       // a square; p.x: how much it glows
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
            let v = ray(m.clip.xy);
            let from_ = m.pos - vec3f(cos(p.x), sin(p.x), 0.0) * p.z * 0.5;
            // The stretch of this ray inside the ball around the beam.
            let o = g.eye.xyz - m.pos;
            let b = dot(o, v) / dot(v, v); let c = (dot(o, o) - p.z * p.z * 0.3) / dot(v, v);
            let h = b * b - c;
            if (h > 0.0) {
                let s0 = max(-b - sqrt(h), 0.05); let s1 = min(-b + sqrt(h), far);
                let n = 14;
                for (var k = 0; k < n; k++) {
                    let s = mix(s0, s1, (f32(k) + screen_dots) / f32(n));
                    let w = g.eye.xyz + v * s - from_;
                    let r = length(w.xy);
                    if (s1 <= s0 || r > p.z || r < 0.2) { continue; }
                    let off = gap(atan2(w.y, w.x), p.x) / p.y;
                    let thick = 0.06 + r * 0.16;
                    let drop = abs(w.z + r * 0.09) / thick;
                    if (off < 1.0 && drop < 1.0) {
                        let dust = 0.45 + 0.9 * noise(w.xy * 2.6 + vec2f(time * 0.3, w.z * 5.0 - time * 0.2));
                        let body = (1.0 - off * off) * (1.0 - drop * drop) * (1.0 - r / p.z) * dust;
                        if (body > 0.02) { a += body * reach(from_ + w, from_ + vec3f(cos(p.x), sin(p.x), 0.0) * 0.1); }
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
            a = floor(k * k * k * 12.0 + screen_dots) / 12.0;
            a *= clamp((far - m.z) / (p.x * 0.6) + 0.6, 0.0, 1.0);
        }
        case 7u: {                                                             // a glint: four thin arms; p.x size in texels
            let c = floor(m.at * PPU) + 0.5; let r = p.x;
            let arm = select(0.0, 1.0, (abs(c.x) < 0.6 && abs(c.y) < r) || (abs(c.y) < 0.6 && abs(c.x) < r));
            a = arm * (1.0 - (abs(c.x) + abs(c.y)) / (r + 1.5)) + select(0.0, 0.5, max(abs(c.x), abs(c.y)) < 1.6 && r > 3.0);
        }
        case 8u: {                                                             // smoke: p.x seed, p.y thickness, p.z radius
            let c = (floor(m.at * PPU) + 0.5) / PPU;
            let puff = noise(c * 6.0 + p.x * 40.0);
            a = floor(clamp((1.0 - length(c) / p.z) * 1.7 - puff * 0.8, 0.0, 1.0) * p.y * 5.0 + screen_dots) / 5.0;
            a *= clamp((far - m.z) / 0.25 + 0.5, 0.0, 1.0) * clamp(m.z * 2.0 - 0.4, 0.0, 1.0);
            add = 0.0;
        }
        case 10u: {                                                            // the mark of a sole: p way it points, half its length
            let dir = vec2f(cos(p.x), sin(p.x));
            let u = dot(q, dir) / p.y; let v = dot(q, vec2f(-dir.y, dir.x)) / p.y;
            let ball = length(vec2f((u - 0.35) / 0.62, v / 0.44)); let heel = length(vec2f((u + 0.68) / 0.3, v / 0.32));
            a = select(0.0, 1.0, min(ball, heel) + 0.35 * hash(floor(spot * PPU)) < 1.05); add = 0.0;
        }
        case 11u: {                                                            // light through a hole, in dusty air: p angle, from the light to the hole, how far beyond, half as wide as the hole
            let v = ray(m.clip.xy); let dir = vec2f(cos(p.x), sin(p.x)); let across = vec2f(-dir.y, dir.x);
            let o = g.eye.xyz - (m.pos - vec3f(dir * (p.y + 0.5 + p.z * 0.5), 0.0));
            let u = vec2f(dot(o.xy, dir), dot(v.xy, dir)); let w = vec2f(dot(o.xy, across), dot(v.xy, across));
            // It is a wedge with its edge at the light, cut off by the hole's sides and its lintel; so is the stretch of this ray in it.
            let over = tile_at(vec2i(floor(g.eye.xy - o.xy + dir * p.y))).b * 8.0 - m.pos.z;
            let up = over / (p.y + select(0.5, -0.4, over < 0.0)); let k = p.w / p.y;
            var s = within(vec2f(0.05, far), p.y + 0.45 - u.x, -u.y);
            s = within(s, u.x - p.y - 0.5 - p.z, u.y);
            s = within(s, w.x - k * u.x, w.y - k * u.y);
            s = within(s, -w.x - k * u.x, -w.y - k * u.y);
            s = within(s, o.z - up * u.x, v.z - up * u.y);
            if (s.y > s.x) {
                let drift = select(time, 0.0, g.wet.z > 0.5);
                for (var i = 0; i < 4; i++) {
                    let t = mix(s.x, s.y, (f32(i) + screen_dots) * 0.25);
                    let at = g.eye.xyz + v * t;
                    let thin = clamp(1.0 - (u.x + u.y * t - p.y - 0.5) / p.z, 0.0, 1.0);
                    a += thin * (0.35 + 1.1 * noise(at.xy * 2.3 + vec2f(drift * 0.13, at.z * 2.0 - drift * 0.09)));
                }
                a = floor(a * 0.25 * min((s.y - s.x) * length(v), 2.0) * 0.5 * 12.0 + screen_dots) / 12.0 * select(1.0, 0.5, g.wet.w >= 1.5);
            }
        }
        default: {                                                             // 9: a thin ring: p radius, width, fraction drawn
            let turn = fract((atan2(q.y, q.x) + TAU * 0.25) / TAU);
            if (abs(d - p.x) < p.y && turn <= p.z) { a = 1.0; }
        }
    }
    a *= f32(m.meta_.w) / 255.0;
    if (a <= 0.004) { discard; }
    var c = to_linear(m.color.rgb) * f32(m.meta_.z) / 16.0;
    if ((m.meta_.y & 1u) != 0u) {
        // Motes in the beam catch it, whatever lies behind them.
        let p = g.eye.xyz + ray(m.clip.xy) * m.z;
        c *= min(light, vec3f(0.9)) + g.amb.rgb * 0.6 + select(0.0, 1.0, m.meta_.x == 0u) * vec3f(1.0, 0.7, 0.4) * beam(normalize(p - g.eye.xyz)) * g.hand_color[0].a * 2.2 / (1.0 + m.z * 0.25);
    }
    if (g.wet.x > 0.5) { a *= 0.15; }
    return vec4f(c * a / g.out_.y, clamp(a * (1.0 - add), 0.0, 1.0));
}
