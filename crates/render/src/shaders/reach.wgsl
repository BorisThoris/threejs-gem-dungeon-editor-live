// The way of light, for all that asks a lamp: its light on things, what shines in dust, and the air between. A floor without great
// heights asks with `level_floor.wgsl` before this, one with them with `high_floor.wgsl`: which it is is known when the program is
// made, and not at each step.

/// How much of a light gets past something round that stands on the way, 0 to 1. `c` is its middle and `d` the light, both from the
/// point that is lit; `top` its height. The edge is as soft as a flame is wide, and softer the nearer it stands to the flame.
/// What stands close to the light hides no more than `most` for each tile it is away: a lamp in the hand would lose half the room.
fn past(c: vec2f, d: vec3f, z: f32, top: f32, most: f32) -> f32 {
    let flat2 = max(dot(d.xy, d.xy), 1e-6);
    let k = dot(c, d.xy) / flat2;
    if (k <= 0.0 || k >= 1.0) { return 1.0; }
    let soft = min(0.03 + 0.2 * k, 0.15);
    let wide = min(0.35, most * (1.0 - k) * sqrt(flat2));
    let side = smoothstep(wide - soft, wide + soft, length(c - d.xy * k));
    return max(side, smoothstep(top - soft, top + soft * 0.5, z + d.z * k));
}

/// Whether a ray only goes by the edge of a solid tile, where the wall leans back and nothing is in the way: the eye sees round it,
/// and so must the lamp. `level.rs` says how far it leans, and on which sides.
fn leans_by(t: vec2i, o: vec4f, a: vec2f, inv: vec2f) -> bool {
    if ((o.r < 0.5) | (o.g > 0.5)) { return false; }
    let v = u32(o.g * 255.0 + 0.5);
    let back = vec4f((vec4u(v) >> vec4u(3u, 4u, 5u, 6u)) & vec4u(1u)) * f32(v & 7u) * 0.05;
    let p = (vec2f(t) + back.xz - a) * inv; let q = (vec2f(t) + 1.0 - back.yw - a) * inv;
    let far = max(p, q);
    return any(min(p, q) > far.yx);
}

/// `takes_in` and `foot`, for who knows how the heights are written.
fn takes_here(o: vec4f, t: vec2i, z: f32) -> f32 {
    if (o.r > 0.5 || o.r <= 0.0) { return 0.0; }
    var top = o.b * 8.0;
    if (HEIGHTS) { top = high(t, 0).y; }
    return takes_under(o, top - z);
}
fn foot_here(t: vec2i) -> f32 { if (HEIGHTS) { return high(t, 0).x; } return tile_at(t).a * 8.0 - 2.0; }

/// How much light gets from b to a: a walk over the tile grid, the one the rules use (`nav::clear`), with height added:
/// a ray also has to pass under every lintel, under a door that is only part way up, over a rise in the ground and over low
/// furniture. `most`: see `past`. Returns how much of it gets by, and what the air on its way took: a power of e. `light_goes` in
/// lightway.rs is the same walk, along upright walls. Written out and not by `cell_at`: most of what a frame costs is spent here.
/// `&` and `|` where both sides are cheap: `&&` and `||` are a branch each once Direct3D has them.
fn walks(a: vec3f, b: vec3f, most: f32) -> vec2f {
    let d = b - a;
    let len = max(length(d.xy), 1e-3); let whole = length(d);
    let airy = g.air.x > 0.0; let misty = g.fall.z > 0.0;
    var t = vec2i(floor(a.xy));
    let e = vec2i(floor(b.xy)); let from_t = t;
    let own = tile_at(t);
    let grace = select(0.0, 1.05 / len, own.r > 0.5);
    let inv = 1.0 / max(abs(d.xy), vec2f(1e-5));
    let st = select(vec2i(-1), vec2i(1), d.xy > vec2f(0.0));
    let f = a.xy - vec2f(t);
    var next = select(f, 1.0 - f, d.xy > vec2f(0.0)) * inv;
    var left = 1.0; var took = 0.0; var last = 0.0; var here = own;
    // The ground and the ceiling where we begin. Mist lies on the ground, which is asked for at both ends and not at every step.
    var h = vec2f(own.a * 8.0 - 2.0, own.b * 8.0);
    if (HEIGHTS) { h = high(t, 0); }
    var on = vec2f(h.x, 0.0); if (misty) { on.y = foot_here(e); }
    // From the leaf of a shut door light goes along it, over the door's other tiles, as long as it stays on one side of its middle.
    let side = (a.xy - vec2f(t) - 0.5) * (b.xy - vec2f(t) - 0.5);
    var leaf = false;
    if (own.r < 0.5) {
        let mid = vec2f(t) + 0.5 - a.xy;
        let by = (own.g > 0.0) & (length(mid) > 0.46);
        leaf = (a.z > h.y + 0.05) & (h.y < 7.9);
        // The far side of a pillar's own tile is in its shadow too.
        let stuff = h.x + own.g * 8.0;
        if (by & (a.z < stuff)) { left = past(mid, d, a.z, stuff, most); }
    }
    for (var i = 0; i < 40; i++) {
        // The tile we are in, up to where the way leaves it.
        let leaves = min(min(next.x, next.y), 1.0);
        let mid_z = a.z + d.z * (last + leaves) * 0.5;
        if (airy) { took += takes_here(here, t, mid_z) * (leaves - last) * whole; }
        if (misty) { took += mist_at(mid_z, mix(on.x, on.y, (last + leaves) * 0.5)) * (leaves - last) * whole; }
        last = leaves;
        if (t.x == e.x && t.y == e.y) { return vec2f(left, took); }
        var u = next.x;
        if (next.x < next.y) { t.x += st.x; next.x += inv.x; } else { u = next.y; t.y += st.y; next.y += inv.y; }
        if (u >= 1.0) { return vec2f(left, took); }
        if (u <= grace) { if (airy) { here = tile_at(t); } continue; }
        let o = tile_at(t);
        here = o;
        if (leans_by(t, o, a.xy, inv * vec2f(st))) { continue; }
        let z = a.z + d.z * u; let z_out = a.z + d.z * min(min(next.x, next.y), 1.0);
        var top = o.b * 8.0 + 0.05; var stuff = o.g * 8.0;
        if (HEIGHTS) {
            if (free_of(o, min(z, z_out), max(z, z_out))) { continue; }
            // Of what is solid the top, of what is open the ground and the ceiling: one call, for each is written out in full.
            let there = high(t, select(0, 1, o.r > 0.5));
            if (o.r > 0.5) { if (g.sun.w < 0.5 || z < there.x) { return vec2f(0.0); } continue; }
            // A rise in the ground is in the way too.
            if (z < there.x - 0.45) { return vec2f(0.0); }
            top = there.y + 0.05; stuff += there.x;
        }
        else if (o.r > 0.5) { if (g.sun.w < 0.5 || z < o.a * 8.0 - 2.0) { return vec2f(0.0); } continue; }
        // A ledge is a wall to what comes from below it. What the ground does on a floor without any never is.
        else if (min(z, z_out) < o.a * 8.0 - 2.35) { return vec2f(0.0); }
        else { stuff += o.a * 8.0 - 2.0; }
        if (z > top || z_out > top) {
            if (leaf & any((t == from_t) & (side > vec2f(0.0)))) { continue; }
            return vec2f(0.0);
        }
        if (o.g > 0.0) {
            left *= past(vec2f(t) + 0.5 - a.xy, d, a.z, stuff, most);
            if (left < 0.01) { return vec2f(0.0); }
        }
    }
    return vec2f(0.0);
}
/// What is left of a light so far off, if it is seen no further than to its end beside what light is there already: beside.rs.
fn running_out(far: f32, ends: f32) -> f32 { return 1.0 - smoothstep(0.65 * ends, ends, far); }
/// The same for a lamp that may be in another place, seen from here through a hole.
fn passes(a: vec3f, lamp: vec3f, most: f32) -> vec2f {
    var b = lamp;
    // A lamp on the other side of a hole shines through the hole and nowhere else. What is in its way over there, this map does not know.
    if (g.gate.y != 0.0 && (lamp.z - g.gate.x) * g.gate.y > 0.0 && (g.gate.x - a.z) * g.gate.y > 0.0) {
        b = mix(a, lamp, (g.gate.x - a.z) / (lamp.z - a.z));
        // The sides of a shaft through rock are crooked, and stand out a little past its tile.
        b = vec3f(b.xy + clamp(lamp.xy - b.xy, vec2f(-0.15), vec2f(0.15)), b.z);
        // Whether it is open there: rock is not, nor is ground or a roof that lies between the hole and here.
        let t = vec2i(floor(b.xy)); let o = tile_at(t);
        var h = vec2f(o.a * 8.0 - 2.0, o.b * 8.0);
        if (HEIGHTS) { h = high(t, 0); }
        if ((o.r > 0.5) | (select(g.gate.x - h.x, h.y - g.gate.x, g.gate.y > 0.0) < -0.02)) { return vec2f(0.0); }
    }
    return walks(a, b, most);
}
/// For `past`: the lamp in the hand, which is told by the sign of its color.a, and every other.
fn most_of(a: f32) -> f32 { return select(9.0, 0.14, a < 0.0); }
/// For what shines in the place it stands in and nowhere else, as a sentry does along its cone: no hole is between them.
fn reach(a: vec3f, b: vec3f, most: f32) -> f32 { return walks(a, b, most).x; }
