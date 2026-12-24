// Pixels that know where they were born, where they are going and when they get there. Written once; the rest is this formula.
struct Air {
    now: vec4f,   // the ether's own clock; picture pixels to an interface pixel; how thick the dust is; seconds since the last shot
    shot: vec4f,  // where it left the gun; the upper edge of the status strip, in picture pixels
    way: vec4f,   // where it went; how far
}
@group(2) @binding(0) var<uniform> air: Air;
const ETHER: vec3f = vec3f(0.47, 0.94, 0.86);

struct In {
    @location(0) a: vec4f,     // where it starts: world, or picture pixels when `spaces` has 1; when it is born
    @location(1) b: vec4f,     // where it ends: world, or picture pixels when `spaces` has 2; thrown things: their speed. How long it lives
    @location(2) p: vec4f,     // thrown: gravity, drag, height of the floor, wander. Sent: thrown first by this much (xyz), how far it bends (share of the way)
    @location(3) color: vec4f, // as the eye sees it; a: how much of it is light of its own
    @location(4) meta_: vec4u, // 0 thrown, 1 sent; spaces; size in half texels; flags: 1 becomes ether on the way, 2 begins as ether, 4 is at speed already
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) color: vec4f,
    @location(1) @interpolate(flat, either) at: vec4f, // distance along the view; how far into the interface; how much of it shows; 1 for dust
}
fn unseen() -> Mid { var o: Mid; o.clip = vec4f(2.0, 2.0, 2.0, 1.0); return o; }
/// Pixels of a picture `size` big, and distance. What is behind the eye comes in from below the picture's edge.
fn onto(p: vec3f, size: vec2f) -> vec3f {
    let c = place(p);
    if (c.w < 0.12) { let side = dot(p - g.eye.xyz, g.right.xyz); return vec3f(size.x * (0.5 + 0.35 * clamp(side, -1.0, 1.0)), size.y + 12.0, 0.12); }
    return vec3f((c.x / c.w * 0.5 + 0.5) * size.x, (0.5 - c.y / c.w * 0.5) * size.y, c.w);
}
/// Thrown: slowed by the air, pulled down, and bounced twice at most.
fn thrown(v: In, t: f32) -> vec3f {
    let slow = select(t, (1.0 - exp(-v.p.y * t)) / max(v.p.y, 0.001), v.p.y > 0.0);
    let wob = v.a.w * 7.3 + v.a.x * 3.0;
    var p = vec3f(v.a.xy + v.b.xy * slow + vec2f(sin(t * 2.3 + wob) + sin(t * 3.7 + wob * 1.7) * 0.5, cos(t * 2.0 + wob * 1.3)) * v.p.w * min(t, 1.0), v.a.z);
    let grav = v.p.x;
    if (grav <= 0.0) { p.z += v.b.z * slow - 0.5 * grav * t * t; return p; }
    var left = t; var h = max(v.a.z - v.p.z, 0.0); var up = v.b.z;
    for (var i = 0; i < 3; i++) {
        let land = (up + sqrt(up * up + 2.0 * grav * h)) / grav;
        if (left < land) { p.z = v.p.z + h + up * left - 0.5 * grav * left * left; return p; }
        left -= land; up = (grav * land - up) * 0.36; h = 0.0;
    }
    p.z = v.p.z;
    return p;
}
fn square(at: vec3f, px: f32, i: u32, size: vec2f) -> vec4f {
    let side = max(round(px), 1.0);
    let q = floor(at.xy - side * 0.5 + 0.5) + vec2f(f32(i & 1u), f32(i >> 1u)) * side;
    return vec4f(q.x / size.x * 2.0 - 1.0, 1.0 - q.y / size.y * 2.0, depth_of(at.z), 1.0);
}
@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    let t = air.now.x - v.a.w; let u = t / v.b.w;
    if (u < 0.0 || u >= 1.0) { return unseen(); }
    var o: Mid;
    // Whatever has an end in the glass is drawn there, on the interface's own pixels; the rest on the scene's.
    let size = select(g.size.xy, g.fine.xy, v.meta_.y != 0u);
    let texel = f32(v.meta_.z) * 0.5 / PPU * size.y * 0.5 / g.up.w;
    if (v.meta_.x == 0u) {
        let at = onto(thrown(v, t), size);
        if (at.z <= 0.12) { return unseen(); }
        // Dies by growing small, then by sparseness: never by blinking.
        o.clip = square(at, texel / at.z * (1.0 - smoothstep(0.7, 1.0, u) * 0.6), i, size);
        o.color = v.color; o.at = vec4f(at.z, 0.0, 1.0 - smoothstep(0.6, 1.0, u), 0.0);
        return o;
    }
    let from_ui = (v.meta_.y & 1u) != 0u; let to_ui = (v.meta_.y & 2u) != 0u;
    // It bursts loose, hangs, and then is taken.
    let loose = 1.0 - exp(-t * 7.0);
    var k = select(u * u * (2.0 - u), u * u * (3.0 - 2.0 * u), from_ui);
    if ((v.meta_.w & 4u) != 0u) { k = u * (1.7 - 0.7 * u); }
    var p0 = vec3f(v.a.xy + v.p.xy * loose, 1.0); var p1 = vec3f(v.b.xy, 1.0);
    if (!from_ui) { p0 = onto(v.a.xyz + v.p.xyz * loose, size); }
    if (!to_ui) { p1 = onto(v.b.xyz, size); }
    let way = p1.xy - p0.xy;
    let across = vec2f(-way.y, way.x);
    // The way bows, and a thread twists as it is drawn out.
    let twist = sin(u * 9.0 + v.a.w * 40.0) * 28.0 * size.y / 360.0 * (1.0 - k) * k;
    let z = mix(select(p0.z, p1.z, from_ui), select(p1.z, p0.z, to_ui), k);
    var at = vec3f(mix(p0.xy, p1.xy, k) + across * v.p.w * sin(k * 3.14159265) + normalize(across + vec2f(0.001, 0.0)) * twist, max(z, 0.12));
    // The strip can be read through all of it: a grain runs along above its edge, and goes in only where it belongs.
    let apart = min(select(1e6, abs(at.x - p0.x), from_ui), select(1e6, abs(at.x - p1.x), to_ui)) / air.now.y;
    let rim = air.shot.w - (1.0 + 7.0 * hash(vec2f(v.a.w * 13.0, v.b.w * 91.0))) * air.now.y;
    at.y = mix(at.y, min(at.y, rim), smoothstep(5.0, 16.0, apart));
    let w0 = select(texel / p0.z, air.now.y, from_ui); let w1 = select(texel / p1.z, air.now.y, to_ui);
    var inside = select(select(0.0, k, to_ui), 1.0 - k, from_ui);
    if (from_ui && to_ui) { inside = 1.0; }
    var color = v.color.rgb;
    if ((v.meta_.w & 1u) != 0u) { color = mix(color, ETHER * (0.75 + 0.35 * max(color.r, max(color.g, color.b))), smoothstep(0.15, 0.75, u)); }
    if ((v.meta_.w & 2u) != 0u) { color = mix(ETHER * (0.8 + 0.3 * v.color.g), color, smoothstep(0.3, 0.95, u)); }
    o.clip = square(at, min(mix(w0, w1, k), 2.0 * air.now.y), i, size);
    o.color = vec4f(color, v.color.a); o.at = vec4f(at.z, inside, 1.0, 0.0);
    return o;
}

/// Fine dust round the eye, in a box that goes with it but whose dust stays where it is in the world. Bodies push it aside
/// and leave it turning; a ball leaves a tunnel in it. No buffer: each grain is worked out from its number.
@vertex fn dust(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> Mid {
    let n = f32(id);
    let r = vec3f(hash(vec2f(n, 1.3)), hash(vec2f(n, 7.9)), hash(vec2f(n, 3.1)));
    let time = air.now.x;
    let box = vec3f(9.0, 9.0, 3.2);
    let drift = r * box + vec3f(sin(time * 0.31 + r.z * TAU) * 0.35 + time * 0.05, cos(time * 0.27 + r.x * TAU) * 0.35, sin(time * 0.4 + r.y * TAU) * 0.12 - time * 0.03);
    let middle = g.eye.xyz + vec3f(g.fwd.xy * 4.2, 0.0);
    var p = middle + (fract((drift - middle) / box) - 0.5) * box;
    var stir = 0.0;
    // The first body is the player's own.
    for (var k = 1; k < 8; k++) {
        let b = g.movers[k];
        if (b.z <= 0.0) { break; }
        let to = p.xy - b.xy; let d = max(length(to), 0.05);
        let near = exp(-d * d / (b.z * b.z * 9.0 + 0.25)) * step(p.z, b.w + 0.6);
        let a = near * (1.6 + sin(time * 2.6 + r.x * TAU) * 0.8);
        p = vec3f(b.xy + turned_(to / d, a) * (d + near * (b.z + 0.35)), p.z + near * 0.35 * sin(time * 3.1 + r.y * TAU));
        stir = max(stir, near);
    }
    if (air.now.w < 1.6) {
        let along = dot(p - air.shot.xyz, air.way.xyz);
        if (along > 0.0 && along < air.way.w) {
            let off = p - air.shot.xyz - air.way.xyz * along; let d = max(length(off), 0.02);
            let puff = exp(-d * d * 9.0) * exp(-air.now.w * 2.4) * smoothstep(0.0, 0.05, air.now.w);
            p += off / d * puff * 0.55 + cross(air.way.xyz, off / d) * puff * sin(air.now.w * 6.0) * 0.6;
            stir = max(stir, puff * 1.5);
        }
    }
    let at = onto(p, g.size.xy);
    let lit = beam(normalize(p - g.eye.xyz)) * g.hand_color[0].a * air.now.z * exp(-max(at.z - 2.0, 0.0) * 0.28) * (0.4 + 0.6 * r.x) * (1.0 + 2.0 * stir);
    if (at.z < 0.8 || lit < 0.03) { return unseen(); }
    var o: Mid;
    // Never more than a pixel or two: a grain near the eye is out of focus, not a tile.
    o.clip = square(at, min(0.6 / PPU * g.size.y * 0.5 / g.up.w / at.z, g.size.y / 240.0), i, g.size.xy);
    o.color = vec4f(vec3f(1.0, 0.8, 0.56) * lit * 0.4, 1.0); o.at = vec4f(at.z, 0.0, clamp(lit * 1.4, 0.0, 1.0), 1.0);
    return o;
}
fn turned_(v: vec2f, a: f32) -> vec2f { let s = sin(a); let c = cos(a); return vec2f(v.x * c - v.y * s, v.x * s + v.y * c); }

/// In the scene, before the bloom. t1: shape, t2: light
@fragment fn world(m: Mid) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let p = g.eye.xyz + ray(m.clip.xy) * m.at.x;
    if (m.at.z * gets_here(p) <= bayer_big(px)) { discard; }
    if (m.at.w > 0.5) { return vec4f(m.color.rgb / g.out_.y, 0.0); }
    let light = light_at(px).rgb * g.out_.y + g.amb.rgb * 0.6 + vec3f(1.0, 0.7, 0.4) * beam(normalize(p - g.eye.xyz)) * g.hand_color[0].a * 0.8 / (1.0 + m.at.x * 0.25);
    return vec4f(to_linear(m.color.rgb) * mix(light, vec3f(1.9), m.color.a) / g.out_.y, 1.0);
}
/// Over the interface. Behind things while it is still down there, and lit as they are; its own light once it is in the glass.
@fragment fn glass(m: Mid) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy) / i32(g.fine.z);
    let far = far_of(textureLoad(t1, px, 0));
    if (m.at.y < 0.3 && far > 0.0 && far < m.at.x - 0.3) { discard; }
    let light = light_at(px).rgb * g.out_.y + g.amb.rgb * 0.6;
    let own = max(m.color.a, smoothstep(0.02, 0.35, m.at.y));
    return vec4f(to_srgb(to_linear(m.color.rgb) * mix(min(light * 1.2, vec3f(1.2)), vec3f(1.0), own)), 1.0);
}
