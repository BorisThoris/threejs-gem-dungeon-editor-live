// Grains that decide nothing, moved on by one frame. Each texel is one grain: where it is and how old (a), how it moves and
// how hot it is (b), and what it is, written once at birth (c). Positions are kept near a moving origin, so that half floats
// will do where full ones cannot be drawn into.
struct Swarm {
    step: vec4f,   // seconds this frame; the ether's clock; texels across; texels down
    origin: vec4f, // where 0 is in the world
    shift: vec4f,  // how far the origin moved this frame; w: the oldest live slot
    shot: vec4f,   // where the last ball left the gun; w: seconds since
    way: vec4f,    // which way it went; w: how far
}
@group(2) @binding(0) var<uniform> s: Swarm;
@group(2) @binding(1) var ta: texture_2d<f32>;
@group(2) @binding(2) var tb: texture_2d<f32>;
@group(2) @binding(3) var tc: texture_2d<f32>;

/// Flame (0) burns down into smoke; sparks (1) cool to ash and lie; crumbs (2) fall and lie; smoke (3) rises and thins.
fn kind_of(c: vec4f) -> u32 { return u32(round(c.a * 255.0)) & 3u; }
fn life_of(c: vec4f) -> f32 { return f32(u32(round(c.a * 255.0)) >> 2u) * 0.15; }

/// Wind that turns without piling up anywhere: the curl of two noise fields.
fn curl(p: vec3f, t: f32) -> vec3f {
    let q = p.xy * 0.9 + vec2f(t * 0.21, -t * 0.17); let d = 0.3;
    let a = vec2f(noise(q + vec2f(0.0, d)) - noise(q - vec2f(0.0, d)), noise(q - vec2f(d, 0.0)) - noise(q + vec2f(d, 0.0)));
    return vec3f(a * 2.0, (noise(q * 1.7 + vec2f(p.z, t * 0.3)) - 0.5) * 0.8);
}

struct Out { @location(0) a: vec4f, @location(1) b: vec4f }
@vertex fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
@fragment fn advance(@builtin(position) at: vec4f) -> Out {
    let px = vec2i(at.xy);
    let a = textureLoad(ta, px, 0); let b = textureLoad(tb, px, 0); let c = textureLoad(tc, px, 0);
    var o: Out;
    let life = life_of(c);
    if (a.w >= life) { o.a = a; o.b = b; return o; }
    let dt = s.step.x; let t = s.step.y;
    let kind = kind_of(c);
    var p = a.xyz - s.shift.xyz; var v = b.xyz; var heat = b.w;
    let smoke = kind == 3u || (kind == 0u && heat < 0.3);
    let w = p + s.origin.xyz;
    // What each kind is like: falls by, lifted by its heat, held back by the air, moved by the wind, cools by.
    var fall = 0.0; var lift = 0.0; var drag = 0.0; var wind = 0.0; var cool = 0.0;
    if (smoke) { lift = 0.5; drag = 2.2; wind = 0.9; cool = 0.2; }
    else if (kind == 0u) { lift = 4.2 * heat; drag = 3.0; wind = 1.4; cool = 1.25; }
    else if (kind == 1u && heat < 0.1) { fall = 1.4; drag = 2.6; wind = 0.9; } // burnt out: a flake of ash, coming down slowly
    else if (kind == 1u) { fall = 5.5; drag = 0.9; wind = 0.3; cool = 0.7; }
    else { fall = 9.8; drag = 0.4; }
    var acc = vec3f(0.0, 0.0, lift - fall) + curl(w, t + f32(px.x) * 0.001) * wind;
    // Bodies push through and leave it turning; a ball leaves a tunnel.
    for (var k = 1; k < 8; k++) {
        let m = g.movers[k];
        if (m.z <= 0.0) { break; }
        let to = w.xy - m.xy; let d = max(length(to), 0.05);
        let near = exp(-d * d / (m.z * m.z * 4.0 + 0.1)) * step(w.z, m.w + 0.4);
        acc += vec3f(to / d * 6.0 + vec2f(-to.y, to.x) / d * 3.0, 1.0) * near * (1.0 - 0.8 * f32(kind == 2u));
    }
    if (s.shot.w < 0.35) {
        let along = dot(w - s.shot.xyz, s.way.xyz);
        if (along > 0.0 && along < s.way.w) {
            let off = w - s.shot.xyz - s.way.xyz * along; let d = max(length(off), 0.02);
            acc += (off / d * 30.0 + s.way.xyz * 12.0) * exp(-d * d * 14.0) * (1.0 - s.shot.w / 0.35);
        }
    }
    v = (v + acc * dt) * exp(-drag * dt);
    heat = max(heat - cool * dt, 0.0);
    var n = p + v * dt;
    // Walls of the floor plan: back off the way it came in.
    let cell = vec2i(floor(n.xy + s.origin.xy));
    let tile = tile_at(cell);
    let solid = tile.r > 0.5;
    if (solid || (n.z + s.origin.z < tile.g * 8.0 && p.z + s.origin.z >= tile.g * 8.0 - 0.02)) {
        if (solid) {
            let was = vec2i(floor(p.xy + s.origin.xy));
            if (was.x != cell.x) { v.x = -v.x * 0.3; n.x = p.x; }
            if (was.y != cell.y) { v.y = -v.y * 0.3; n.y = p.y; }
        } else { n.z = tile.g * 8.0 - s.origin.z; v = vec3f(v.xy * 0.5, -v.z * 0.3); }
    }
    // Whatever the eye sees there: a grain that passed behind the surface it was just in front of has hit it.
    let c0 = place(p + s.origin.xyz); let c1 = place(n + s.origin.xyz);
    if (c1.w > 0.15 && c0.w > 0.15) {
        let q = vec2i(vec2f(c1.x / c1.w * 0.5 + 0.5, 0.5 - c1.y / c1.w * 0.5) * g.size.xy);
        if (all(q >= vec2i(0)) && all(q < vec2i(g.size.xy))) {
            let shape = textureLoad(t1, q, 0);
            let far = far_of(shape);
            if (far > 0.0 && c1.w > far + 0.02 && c0.w <= far + 0.02 && c1.w - far < 0.4) {
                let nrm = normal_of(shape);
                v = (v - nrm * dot(v, nrm) * 1.35) * 0.55;
                n = p + nrm * 0.01;
            }
        }
    }
    // The floor of the tile it is over (alpha: (ground + 2) / 8; of a solid one only under a sky) catches what the picture does not.
    let under = tile_at(vec2i(floor(n.xy + s.origin.xy)));
    let ground = select(under.a, 0.0, (under.r > 0.5) && (g.sun.w < 0.5)) * 8.0 - 2.0 - s.origin.z;
    if (n.z < ground) { n.z = ground; v = vec3f(v.xy * 0.55, abs(v.z) * 0.3); }
    // Heavy things come to rest.
    if ((kind == 1u || kind == 2u) && n.z <= ground + 0.01 && length(v) < 0.35) { v = vec3f(0.0); }
    o.a = vec4f(n, a.w + dt); o.b = vec4f(v, heat);
    return o;
}
