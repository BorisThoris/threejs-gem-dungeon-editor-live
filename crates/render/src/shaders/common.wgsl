// Shared by every shader. Everything here must survive translation to GLSL ES 3.00: no storage buffers, no compute.
// World space: x east, y south, z up, one unit to a tile. Art is 32 pixels to the unit.
const PPU: f32 = 32.0;
const TAU: f32 = 6.2831853;

struct Globals {
    eye: vec4f,    // where the eye is; time
    right: vec4f,  // the camera's axes; w: tangent of half the field of view across,
    up: vec4f,     //                       and up
    fwd: vec4f,    // w: far plane
    size: vec4f,   // scene size in pixels; near plane; shadow rays per light
    scr: vec4f,    // window size; whole-number upscale; picture pixels per interface pixel
    out_: vec4f,   // 1 if the window encodes sRGB itself; HDR range of the buffers; floor size in tiles
    fine: vec4f,   // picture size in pixels; picture pixels to one of the scene's, each way; scene pixels to one of the light's
    amb: vec4f,    // what little can be seen without a light; a: how fast the dark closes in with distance
    low: vec4f,    // grade: tint of the shadows; a: saturation
    high: vec4f,   // grade: tint of the lights; a: exposure
    post: vec4f,   // hurt, gloom, white flash, gold flash
    hand_dir: array<vec4f, 2>, // light on what the player holds, in the camera's own axes: the strongest, and the rest
    hand_color: array<vec4f, 2>, // a: how strong the lantern's beam is; how much dust there is for it to show in
    movers: array<vec4f, 8>, // x, y, radius, height of bodies that throw shadows
    wet: vec4f,    // 1 while the inspector's lens is up; seconds since a charge ran through the pools;
                   // 1 when nothing is to stir; 1 when no light is to flicker, and 2 more for high contrast
    air: vec4f,    // how thickly smoke is to be drawn, 0 when there is none; the time it drifts by; how much of the day falls on the player;
                   // how far the stars have turned
    // The sky, where there is one (sky.rs): all nothing below ground.
    sun: vec4f,      // which way the light comes from; 1 if there is a sky at all
    sunlight: vec4f, // its colour; how much of the sky is cloud
    fill: vec4f,     // light from everywhere else up there; how many stars there are to see
    zenith: vec4f,   // the sky overhead; how high the sea stands
    horizon: vec4f,  // and all round; the time clouds go by
    disc: vec4f,     // which way the sun is; 1 where heights are written wide (`high`)
    moon: vec4f,     // and the moon; how high anything on the floor stands
    under: array<vec4f, 4>, // for each two of `movers`: the height a body begins at, and how dark its shadow is
    // The weather over the land (grass.rs): all nothing under a roof's floor and under a lens.
    wind: vec4f,     // which way it blows and how fast; how fast; how far its gusts have come
    fall: vec4f,     // rain, snow and mist, 0 to 1 each; how deep snow lies
    soak: vec4f,     // how wet the ground is; lightning; rime on what is out in the open; how much of the day it is
    warmth: vec4f,   // the nearest place whose ground is warm from below: where, how far round, how much of it
    gas: vec4f,      // 1 when something else than smoke hangs in the air too; -
    // The colours of the land at this hour (palette.txt), where all is well and in the nearest place where it is not: see `tint`.
    fair: array<vec4f, 48>,
    ill: array<vec4f, 48>,
    // What is out of the way (nights.rs), 0 to 1 each: a red moon, lights in the north, lanterns over the village, a rainbow.
    omens: vec4f,
    // Four falling stars: where from, and how bright, below 0 if it comes down to the ground; where to, and how far on it is.
    falls: array<vec4f, 8>,
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var atlas_color: texture_2d<f32>;
@group(0) @binding(2) var atlas_aux: texture_2d<f32>;
// What lies on the floor, cell by cell; a row of what each stuff looks like (pools.rs); then the tiles, r: solid if over a half, else smoke under the ceiling,
// g: furniture's height / 8, b: height of the opening overhead / 8; and heights with more room, where there are slopes or levels. Ask `cell_at`,
// or `clear_of` when all that matters is whether a point is above it all.
@group(0) @binding(3) var ground: texture_2d<f32>;
const CELLS: f32 = 4.0;
const MAP: i32 = 128;
@group(0) @binding(4) var ui_sheet: texture_2d<f32>;
@group(0) @binding(5) var ui_map: texture_2d<f32>;
@group(0) @binding(6) var smooth_: sampler;
@group(0) @binding(7) var chunky: sampler;
@group(0) @binding(8) var flat_color: texture_2d_array<f32>; // floors, then ceilings
@group(0) @binding(9) var flat_aux: texture_2d_array<f32>;
@group(0) @binding(10) var wall_color: texture_2d_array<f32>;
@group(0) @binding(11) var wall_aux: texture_2d_array<f32>;
@group(1) @binding(0) var t0: texture_2d<f32>;
@group(1) @binding(1) var t1: texture_2d<f32>;
@group(1) @binding(2) var t2: texture_2d<f32>;

fn corner(i: u32) -> vec2f { let k = select(i, 6u - i, i > 2u); return vec2f(f32(k & 1u), f32(k >> 1u)); }
fn full(i: u32) -> vec4f { return vec4f(corner(i) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0); }
fn place(p: vec3f) -> vec4f {
    let d = p - g.eye.xyz;
    let z = dot(d, g.fwd.xyz);
    let k = g.fwd.w / (g.fwd.w - g.size.z);
    return vec4f(dot(d, g.right.xyz) / g.right.w, dot(d, g.up.xyz) / g.up.w, z * k - g.size.z * k, z);
}
/// Depth buffer value for a distance along the view.
fn depth_of(z: f32) -> f32 { let k = g.fwd.w / (g.fwd.w - g.size.z); return clamp(k - g.size.z * k / max(z, g.size.z), 0.0, 1.0); }
/// The ray through a pixel, one unit deep.
fn ray(at: vec2f) -> vec3f { let n = at / g.size.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0); return g.fwd.xyz + g.right.xyz * n.x * g.right.w + g.up.xyz * n.y * g.up.w; }

// --- the shape buffer: normal in rg, distance along the view in ba. Glow and gloss share the colour buffer's alpha.
fn pack_shape(n: vec3f, z: f32) -> vec4f {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let o = select((1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0)), p, n.z >= 0.0);
    let d = clamp(z / g.fwd.w, 0.0, 0.99998) * 255.0;
    return vec4f(o * 0.5 + 0.5, floor(d) / 255.0, fract(d));
}
fn normal_of(s: vec4f) -> vec3f {
    let p = s.rg * 2.0 - 1.0;
    let z = 1.0 - abs(p.x) - abs(p.y);
    let o = select((1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0)), p, z >= 0.0);
    return normalize(vec3f(o, z));
}
fn far_of(s: vec4f) -> f32 { return (round(s.b * 255.0) + s.a) / 255.0 * g.fwd.w; }
// Under a lens the topmost step of glow is kept for what the lens has coloured.
fn pack_alpha(glow: f32, gloss: f32) -> f32 { return pack_marked(min(glow, 1.0 - 0.067 * g.wet.x), gloss); }
fn pack_marked(glow: f32, gloss: f32) -> f32 { return (floor(clamp(glow, 0.0, 1.0) * 15.0 + 0.5) * 16.0 + floor(clamp(gloss, 0.0, 1.0) * 15.0 + 0.5)) / 255.0; }
fn glow_of(a: f32) -> f32 { return floor(round(a * 255.0) / 16.0) / 15.0; }
fn gloss_of(a: f32) -> f32 { let v = round(a * 255.0); return (v - floor(v / 16.0) * 16.0) / 15.0; }

/// The light on a pixel of the scene. t2: light
fn light_at(px: vec2i) -> vec4f { return textureLoad(t2, px / i32(g.fine.w), 0); }

/// Light is worked out once per texel of the world, not per pixel of the screen, so it sits on the art like paint.
fn texel_of(p: vec3f, n: vec3f) -> vec3i { return vec3i(floor((p + n * 0.012) * PPU)); }

/// 4x4 ordered dither, 0..1.
fn bayer(p: vec2i) -> f32 {
    let x = u32(p.x & 3); let y = u32(p.y & 3);
    let a = ((x ^ y) & 1u) * 2u + (y & 1u);
    let b = (((x >> 1u) ^ (y >> 1u)) & 1u) * 2u + ((y >> 1u) & 1u);
    return (f32(a * 4u + b) + 0.5) / 16.0;
}
/// The same, fixed to the surface it falls on, whichever way that faces.
fn bayer3(t: vec3i) -> f32 { return bayer(vec2i(t.x + t.z, t.y + t.z)); }
/// How squarely a way out from the eye lies along the lantern's beam.
fn beam(dir: vec3f) -> f32 { let c = dot(dir, g.fwd.xyz); return smoothstep(0.86, 1.0, c); }
fn hash(p: vec2f) -> f32 { var q = fract(vec3f(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
fn noise(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    // `hash` at the four corners in one go: noise is asked for in so many places that its length counts.
    let x = fract((i.xxxx + vec4f(0.0, 1.0, 0.0, 1.0)) * 0.1031); let y = fract((i.yyyy + vec4f(0.0, 0.0, 1.0, 1.0)) * 0.1031);
    let d = x * (y + 33.33) + y * (x + 33.33) + x * (x + 33.33);
    let h = fract((x + y + 2.0 * d) * (x + d));
    let k = mix(h.xz, h.yw, u.x);
    return mix(k.x, k.y, u.y);
}
/// The wind at a place: gusts, going the way it blows. `Sky::gust` says the same.
fn blows_at(p: vec2f) -> vec2f {
    if (g.wind.z < 0.01) { return vec2f(0.0); }
    let to = g.wind.xy / g.wind.z;
    let s = dot(p, to) * 0.35 - g.wind.w;
    return g.wind.xy * (0.75 + 0.4 * sin(s) + 0.25 * sin(s * 2.3 + (p.y * to.x - p.x * to.y) * 0.2));
}
/// Grass that a gust lays over shows its pale side: how light a meadow is at a point, blades and ground alike, so that the wind is
/// seen to cross a hillside.
fn gleam(p: vec2f) -> f32 {
    // The same front as in `blows_at`, narrower and with a ragged edge, and a fainter lull behind it.
    let to = g.wind.xy / max(g.wind.z, 0.01);
    let y = p.y * to.x - p.x * to.y;
    let s = sin(dot(p, to) * 0.35 - g.wind.w + 0.5 * sin(y * 0.7 + 2.0) + 0.3 * sin(y * 1.7));
    return 1.0 + s * s * s * select(0.3, 0.65, s > 0.0) * min(g.wind.z * 0.25, 1.0) * (1.0 - 0.7 * g.fall.w);
}
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2627, 0.678, 0.0593)); }
fn to_srgb(c: vec3f) -> vec3f { let x = max(c, vec3f(0.0)); return select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3f(0.0031308)); }
fn to_linear(c: vec3f) -> vec3f { return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)); }

/// Brighter than `knee` a colour is held back and comes no nearer than `room` above it. Its hue stays what it was.
fn rolled(c: vec3f, knee: f32, room: f32) -> vec3f {
    let m = max(c.r, max(c.g, c.b));
    if (m <= knee) { return c; }
    return c * ((knee + room * (1.0 - exp((knee - m) / room))) / m);
}
/// Light falls in steps, like paint. The dither lives only near the steps, so flat areas stay flat.
fn band(l: vec3f, dots: f32) -> vec3f {
    let m = max(l.r, max(l.g, l.b));
    if (m < 0.0004) { return vec3f(0.0); }
    let steps = 11.0;
    let v = sqrt(m) * steps;
    let edge = clamp((fract(v) - 0.5) * 2.0 + 0.5, 0.0, 1.0);
    let q = (floor(v) + select(0.0, 1.0, edge > dots)) / steps;
    return l * (mix(q * q, m, 0.35) / m);
}

fn tile_at(t: vec2i) -> vec4f { return textureLoad(ground, clamp(t, vec2i(0), vec2i(g.out_.zw) - 1) + vec2i(0, i32(CELLS) * MAP + 1), 0); }

/// Two heights out of a picture of a floor with slopes or levels: 0 ground and ceiling, 1 the top of what is solid or roofed, and the corner
/// north-west of the tile. Sixteen bits each, in 256ths of a unit, from 64 below. There is room for pictures 2 and 3.
fn high(t: vec2i, k: i32) -> vec2f {
    let v = round(textureLoad(ground, clamp(t, vec2i(0), vec2i(MAP - 1)) + vec2i(k * MAP, (i32(CELLS) + 1) * MAP + 1), 0) * 255.0);
    return v.xz + v.yw / 256.0 - 64.0;
}
/// A tile in units, whatever its heights are written in. Where there is a sky the ceiling is far above 90.
struct Cell { solid: bool, ground: f32, ceil: f32, over: f32, stuff: f32, slack: f32 } // slack: how far its top may be from level; over: the outside top of rock and roofs; stuff: the top of round furniture, 0 for none
fn cell_at(t: vec2i) -> Cell { return cell_of(t, tile_at(t)); }
fn cell_of(t: vec2i, o: vec4f) -> Cell {
    var c: Cell;
    c.solid = o.r > 0.5; c.slack = 0.02;
    if (g.disc.w < 0.5) { c.ground = o.a * 8.0 - 2.0; c.over = c.ground; c.ceil = o.b * 8.0; c.stuff = select(0.0, c.ground + o.g * 8.0, o.g > 0.0); return c; }
    let h = high(t, 0);
    c.ground = h.x; c.ceil = h.y; c.over = h.x;
    if (c.solid || c.ceil < 90.0) { c.over = high(t, 1).x; }
    if (c.solid) { c.slack = select(0.02, 0.5, o.g > 0.5); return c; }
    c.stuff = select(0.0, c.ground + o.g * 8.0, o.g > 0.0);
    return c;
}
// One look answers most steps of most rays where heights are written wide: a is the top of what is solid, or on an open tile of what a
// ray may not go through, in eighths from 2 below, rounded up; b has a bit for the sky overhead, or how high the ceiling is at least, in halves
// (under the sky, how high a cone stands there that holds all of the land in it: `sunlit` in sky.wgsl).
fn clear_of(o: vec4f, z: f32) -> bool { return g.disc.w > 0.5 && o.a < 0.998 && z > o.a * 31.875 - 2.0; }
/// Whether an open tile there has the sky over it.
fn skyward(o: vec4f) -> bool { return g.disc.w > 0.5 && o.r < 0.5 && (u32(round(o.b * 255.0)) & 64u) != 0u; }
/// Whether a ray goes through a tile between two heights with nothing in its way.
fn passes(o: vec4f, low: f32, top: f32) -> bool {
    if (!clear_of(o, low)) { return false; }
    if (o.r > 0.5) { return g.sun.w > 0.5; }
    let b = u32(round(o.b * 255.0));
    return (b & 64u) != 0u || top < f32(b & 63u) * 0.5 - 2.0;
}
/// How high the ground of an open tile is where it is level, and the ceiling of any.
fn foot_of(t: vec2i) -> f32 { if (g.disc.w > 0.5) { return high(t, 0).x; } return tile_at(t).a * 8.0 - 2.0; }
fn lid(t: vec2i) -> f32 { if (g.disc.w > 0.5) { return high(t, 0).y; } return tile_at(t).b * 8.0; }
/// How high the ground is at a point, slopes and all: `rise` in land.rs.
fn ground_in(p: vec2f) -> f32 {
    let t = vec2i(floor(p)); let c = cell_at(t);
    if (g.disc.w < 0.5 || c.solid || tile_at(t).b < 0.5) { return c.ground; }
    let q = p - floor(p);
    let ne = high(t + vec2i(1, 0), 1).y; let sw = high(t + vec2i(0, 1), 1).y;
    if (q.x + q.y <= 1.0) { let nw = high(t, 1).y; return nw + (ne - nw) * q.x + (sw - nw) * q.y; }
    let se = high(t + vec2i(1, 1), 1).y;
    return se + (sw - se) * (1.0 - q.x) + (ne - se) * (1.0 - q.y);
}

/// How thick the smoke is at a point, 0 to 1. It hangs under the ceiling and comes lower the more of it there is.
fn smoke_at(p: vec3f) -> f32 {
    let c = p.xy - 0.5; let i = vec2i(floor(c)); let f = c - floor(c);
    let a = tile_at(i); let b = tile_at(i + vec2i(1, 0)); let d = tile_at(i + vec2i(0, 1)); let e = tile_at(i + vec2i(1, 1));
    let near = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    let open = step(vec4f(a.r, b.r, d.r, e.r), vec4f(0.5)) * near;
    let much = dot(open, vec4f(a.r, b.r, d.r, e.r)) * 2.2 / max(dot(open, vec4f(1.0)), 0.05);
    let under = lid(vec2i(floor(p.xy))) - p.z;
    let thick = much * much;
    return thick * (1.0 - smoothstep(0.25 + 0.9 * much, 0.7 + 1.9 * much, under));
}

// The rows and `tuning::gas` own these; a test in haze.rs holds them to it.
const GAS_RISES: vec4f = vec4f(0.7, 0.4, 0.4, 0.0);
const GAS_DEEP: vec2f = vec2f(0.22, 0.75);
const GAS_EDGE: f32 = 0.25;
const GAS_ROOM: f32 = 2.6;
/// How thick the others are at a point: steam, spores, poison fumes, foul air. Each keeps to its own height and reaches further
/// up and down from there the more of it there is, as the rules have it (`smoke::at`).
fn gas_at(p: vec3f) -> vec4f {
    let c = p.xy - 0.5; let i = vec2i(floor(c)); let f = c - floor(c);
    var much = vec4f(0.0); var all = 0.0;
    for (var k = 0; k < 4; k++) {
        let t = i + vec2i(k & 1, k >> 1u);
        if (t.x < 0 || t.y < 0 || t.x >= MAP || t.y >= MAP || tile_at(t).r > 0.5) { continue; }
        let near = select(1.0 - f.x, f.x, (k & 1) == 1) * select(1.0 - f.y, f.y, k > 1);
        let v = textureLoad(ground, t + vec2i(0, (i32(CELLS) + 2) * MAP + 1), 0);
        much += v * v * near; all += near;
    }
    much /= max(all, 0.05);
    let high = (p.z - foot_of(vec2i(floor(p.xy)))) / GAS_ROOM;
    return much * clamp((vec4f(GAS_DEEP.x) + GAS_DEEP.y * much - abs(vec4f(high) - GAS_RISES)) / GAS_EDGE, vec4f(0.0), vec4f(1.0));
}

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

/// How much light gets from b to a: a walk over the tile grid, the one the rules use (`nav::clear`), with height added:
/// a ray also has to pass under every lintel, under a door that is only part way up, and over low furniture. `most`: see `past`.
fn reach(a: vec3f, b: vec3f, most: f32) -> f32 {
    var left = 1.0;
    let d = b - a;
    let len = max(length(d.xy), 1e-3);
    var t = vec2i(floor(a.xy));
    let e = vec2i(floor(b.xy));
    let grace = select(0.0, 1.05 / len, tile_at(t).r > 0.5);
    let inv = 1.0 / max(abs(d.xy), vec2f(1e-5));
    let st = select(vec2i(-1), vec2i(1), d.xy > vec2f(0.0));
    let f = a.xy - vec2f(t);
    var next = select(f, 1.0 - f, d.xy > vec2f(0.0)) * inv;
    let wide = g.disc.w > 0.5;
    // The far side of a pillar's own tile is in its shadow too.
    let own = tile_at(t);
    let mid = vec2f(t) + 0.5 - a.xy;
    // The ground and the ceiling where we begin.
    var h = vec2f(own.a * 8.0 - 2.0, own.b * 8.0);
    if (wide && own.r < 0.5) { h = high(t, 0); }
    if (own.g > 0.0 && own.r < 0.5 && length(mid) > 0.46 && a.z < h.x + own.g * 8.0) { left = past(mid, d, a.z, h.x + own.g * 8.0, most); }
    // From the leaf of a shut door light goes along it, over the door's other tiles, as long as it stays on one side of its middle.
    let from_t = t;
    let side = (a.xy - vec2f(t) - 0.5) * (b.xy - vec2f(t) - 0.5);
    let leaf = own.r < 0.5 && a.z > h.y + 0.05 && h.y < 7.9;
    // Written out and not by `cell_at`: most of what a frame costs is spent here, and on a floor without great heights a step is one look.
    for (var i = 0; i < 40; i++) {
        if (t.x == e.x && t.y == e.y) { return left; }
        var u = next.x;
        if (next.x < next.y) { t.x += st.x; next.x += inv.x; } else { u = next.y; t.y += st.y; next.y += inv.y; }
        if (u >= 1.0) { return left; }
        let o = tile_at(t);
        if (u <= grace) { continue; }
        let out_u = min(min(next.x, next.y), 1.0);
        let z = a.z + d.z * u; let z_out = a.z + d.z * out_u;
        var top = o.b * 8.0 + 0.05; var stuff = o.g * 8.0;
        if (wide) {
            if (passes(o, min(z, z_out), max(z, z_out))) { continue; }
            // Of what is solid the top, of what is open the ground and the ceiling: one call, for each is written out in full.
            let there = high(t, select(0, 1, o.r > 0.5));
            if (o.r > 0.5) { if (g.sun.w < 0.5 || z < there.x) { return 0.0; } continue; }
            // A rise in the ground is in the way too.
            if (z < there.x - 0.45) { return 0.0; }
            top = there.y + 0.05; stuff += there.x;
        }
        else if (o.r > 0.5) { if (g.sun.w < 0.5 || z < o.a * 8.0 - 2.0) { return 0.0; } continue; }
        // A ledge is a wall to what comes from below it. What the ground does on a floor without any never is.
        else if (min(z, a.z + d.z * out_u) < o.a * 8.0 - 2.35) { return 0.0; }
        else { stuff += o.a * 8.0 - 2.0; }
        if (z > top || z_out > top) {
            if (leaf && ((t.y == from_t.y && side.y > 0.0) || (t.x == from_t.x && side.x > 0.0))) { continue; }
            return 0.0;
        }
        if (o.g > 0.0) {
            left *= past(vec2f(t) + 0.5 - a.xy, d, a.z, stuff, most);
            if (left < 0.01) { return 0.0; }
        }
    }
    return 0.0;
}

// --- the colours of the land, by their names in palette.txt
const SKY_TOP: i32 = 0;
const SKY_MID: i32 = 1;
const SKY_LOW: i32 = 2;
const HAZE: i32 = 3;
const GLOW: i32 = 4;
const CLOUD_LIT: i32 = 5;
const CLOUD_SHADE: i32 = 6;
const CLOUD_HEAVY: i32 = 7;
const CLOUD_RIM: i32 = 8;
const RIDGE_NEAR: i32 = 9;
const RIDGE_FAR: i32 = 10;
const RIDGE_SNOW: i32 = 11;
const SEA_DEEP: i32 = 12;
const SEA_LIGHT: i32 = 13;
const SUN: i32 = 14;
const MOONLIGHT: i32 = 15;
const SHADE: i32 = 16;
const BOUNCE: i32 = 17;
const MEADOW_DARK: i32 = 18;
const MEADOW_LIGHT: i32 = 19;
const LUSH_DARK: i32 = 20;
const LUSH_LIGHT: i32 = 21;
const DRY_DARK: i32 = 22;
const DRY_LIGHT: i32 = 23;
const WOOD_DARK: i32 = 24;
const WOOD_LIGHT: i32 = 25;
const LITTER_DARK: i32 = 26;
const LITTER_LIGHT: i32 = 27;
const SAND_DARK: i32 = 28;
const SAND_LIGHT: i32 = 29;
const ROCK_DARK: i32 = 30;
const ROCK_LIGHT: i32 = 31;
const MARSH_DARK: i32 = 32;
const MARSH_LIGHT: i32 = 33;
const PATH_DARK: i32 = 34;
const PATH_LIGHT: i32 = 35;
const WATER: i32 = 36;
const OAK_DARK: i32 = 37;
const OAK_LIGHT: i32 = 38;
const PINE_DARK: i32 = 39;
const PINE_LIGHT: i32 = 40;
const BIRCH_DARK: i32 = 41;
const BIRCH_LIGHT: i32 = 42;
/// A colour at this hour, so much of it as in the place where something is wrong.
fn tint(name: i32, blight: f32) -> vec4f { return mix(g.fair[name], g.ill[name], blight); }
/// How warm the ground is from below, 0 to 1: no snow lies there and no rime.
fn hearth(p: vec2f) -> f32 { return g.warmth.w * (1.0 - smoothstep(0.7, 1.0, distance(p, g.warmth.xy) / max(g.warmth.z, 0.01) + 0.08 * sin(p.x * 4.0 + 3.0 * sin(p.y * 3.0)))); }
/// How wrong things are, 0 to 1: at a point of the land, and in the sky that way out from the eye.
fn blight_at(p: vec2f) -> f32 { return 0.0; }
fn blight_toward(way: vec3f) -> f32 { return 0.0; }
/// What a meadow is coloured like at a point, for the ground and for the blades on it: lush in the hollows, yellower where it is
/// dry. `broad` is `noise(at * 0.17 + 5.0)`, `fine` is a throw for the pixel or the blade, `k` from its dark tone to its light one.
fn meadow(at: vec2f, broad_: f32, fine: f32, k: f32, b: f32) -> vec3f {
    let broad = broad_ + 0.35 * (noise(at * 0.05 + 31.0) - 0.5);
    let dry = floor(clamp((broad - 0.52) * 2.8 + (fine - 0.5) * 0.5, 0.0, 1.0) * 4.0 + 0.2) / 4.0;
    let lush = floor(clamp((0.46 - broad) * 3.2 + (fine - 0.5) * 0.5, 0.0, 1.0) * 4.0 + 0.2) / 4.0;
    let dark = mix(mix(tint(MEADOW_DARK, b), tint(LUSH_DARK, b), lush), tint(DRY_DARK, b), dry);
    let light = mix(mix(tint(MEADOW_LIGHT, b), tint(LUSH_LIGHT, b), lush), tint(DRY_LIGHT, b), dry);
    return mix(dark, light, k).rgb;
}
/// In so many steps, with the dither only close to where one ends and the next begins: flat tones, and a woven edge.
fn stepped(v: f32, steps: f32, dots: f32) -> f32 {
    let x = v * steps;
    return (floor(x) + select(0.0, 1.0, clamp((fract(x) - 0.5) * 1.8 + 0.5, 0.0, 1.0) > dots)) / steps;
}
