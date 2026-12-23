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
    warmth: vec4f,   // the nearest place whose ground is warm from below: where, how far round (0: none); how green grass is elsewhere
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
// g: furniture's height / 8, b: height of the opening overhead / 8; and heights with more room, where there are slopes or levels. Ask `cell_at`.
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
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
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
    if (g.wind.z < 0.01) { return 1.0; }
    // The same front as in `blows_at`, narrower and with a ragged edge, and a lull behind it.
    let to = g.wind.xy / g.wind.z;
    let q = vec2f(dot(p, to), p.y * to.x - p.x * to.y);
    let s = sin(q.x * 0.35 - g.wind.w + 1.8 * (noise(vec2f(q.x * 0.25, q.y * 0.45) + 40.0) - 0.5));
    let front = smoothstep(0.45, 0.85, s); let lull = smoothstep(0.1, 0.9, -s);
    return 1.0 + (0.8 * front - 0.3 * lull) * smoothstep(1.0, 4.0, g.wind.z) * (1.0 - 0.7 * g.fall.w);
}
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2627, 0.678, 0.0593)); }
fn to_srgb(c: vec3f) -> vec3f { let x = max(c, vec3f(0.0)); return select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3f(0.0031308)); }
fn to_linear(c: vec3f) -> vec3f { return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)); }

/// How much something is white through and through, as snow is: it throws back nearly all of every colour. Below nothing is.
fn white_of(c: vec3f) -> f32 { return smoothstep(0.66, 0.78, min(c.r, min(c.g, c.b))) * step(0.5, g.sun.w); }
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

/// Snow at a point: how deep, how much water is in it or in the ground under it, and how packed, 0 to 1 each; packed as hard as
/// ice above 0.8. It is in the picture of the pools, where no pool lies: `gem_core::snow::shown`. For fragments only.
const ICE: i32 = 17; // its place in `Stuff`
fn flakes(c: vec2i) -> vec3f {
    let v = textureLoad(ground, clamp(c, vec2i(0), vec2i(i32(CELLS) * MAP - 1)), 0);
    if (v.r > 0.0) { return vec3f(0.0, 0.0, 0.0); }
    let k = u32(v.g * 255.0 + 0.5);
    return vec3f(f32(k >> 4u) / 15.0, f32((k >> 2u) & 3u) / 3.0, select(0.0, f32(k & 3u) / 3.0, k > 15u));
}
fn snow_in(at: vec2f) -> vec3f {
    let c = at * CELLS - 0.5; let i = vec2i(floor(c)); let f = c - floor(c);
    return mix(mix(flakes(i), flakes(i + vec2i(1, 0)), f.x), mix(flakes(i + vec2i(0, 1)), flakes(i + vec2i(1, 1)), f.x), f.y);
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
fn cell_at(t: vec2i) -> Cell {
    let o = tile_at(t);
    var c: Cell;
    c.solid = o.r > 0.5; c.slack = 0.02;
    if (g.disc.w < 0.5) { c.ground = o.a * 8.0 - 2.0; c.over = c.ground; c.ceil = o.b * 8.0; c.stuff = o.g * 8.0; return c; }
    let h = high(t, 0);
    c.ground = h.x; c.ceil = h.y; c.over = h.x;
    if (c.solid || c.ceil < 90.0) { c.over = high(t, 1).x; }
    if (c.solid && o.a > 0.5) { c.slack = 0.5; }
    c.stuff = select(0.0, c.ground + o.g * 8.0, o.g > 0.0);
    return c;
}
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

/// What mist takes on a tile's length, `z` high over ground that is `on` high: it lies low, thick over water and hollows and thin on the hills.
fn mist_at(z: f32, on: f32) -> f32 { return 0.085 * g.fall.z * exp(-0.7 * max(z - on - 0.2, 0.0) - 0.14 * max(on - g.zenith.w, 0.0)); }
/// How high the ground of a tile is, whatever its heights are written in.
fn foot(t: vec2i) -> f32 { if (g.disc.w > 0.5) { return high(t, 0).x; } return tile_at(t).a * 8.0 - 2.0; }
/// How high its ceiling is.
fn lid(t: vec2i) -> f32 { if (g.disc.w > 0.5) { return high(t, 0).y; } return tile_at(t).b * 8.0; }

/// What nobody is ever without: the eye's own least light, `LEAST` in compose.wgsl.
const LEAST_SEEN: f32 = 0.030;
/// Dark, never blind: however thick the air is, it hides nothing within reach of a blade (`VEIL_NEAR`, as for the guards), no more than
/// a third of what stands within a few steps, and further off no more than four fifths.
fn most_hid(away: f32) -> f32 { return mix(0.32 * smoothstep(0.8, 3.0, away), 0.8, smoothstep(4.0, 12.0, away)); }
/// What of something at `p` gets to the eye through the air, by two looks on the way: for what is drawn after the air is.
fn gets_here(p: vec3f) -> f32 {
    if (g.air.x <= 0.0 && g.fall.z <= 0.0) { return 1.0; }
    var took = 0.0; let on = foot(vec2i(floor(p.xy)));
    for (var k = 0; k < 2; k++) {
        let q = mix(g.eye.xyz, p, 0.25 + 0.5 * f32(k));
        took += takes_in(tile_at(vec2i(floor(q.xy))), vec2i(floor(q.xy)), q.z) * g.air.x + mist_at(q.z, on);
    }
    let away = distance(p, g.eye.xyz);
    return max(exp(-took * 0.5 * away), 1.0 - most_hid(away));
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

const TAKES: f32 = 0.75;
/// What the air of a tile takes from light on one tile's length, `z` high: `World::air_takes` says the same.
fn takes_in(o: vec4f, t: vec2i, z: f32) -> f32 {
    if (o.r > 0.5 || o.r <= 0.0) { return 0.0; }
    var top = o.b * 8.0;
    if (g.disc.w > 0.5) { top = high(t, 0).y; }
    let much = o.r * 2.2174;
    return TAKES * much * much * (1.0 - smoothstep(0.25 + 0.9 * much, 0.7 + 1.9 * much, top - z));
}

/// How much light gets from b to a: a walk over the tile grid, the one the rules use (`nav::clear`), with height added:
/// a ray also has to pass under every lintel, under a door that is only part way up, over a rise in the ground and over low
/// furniture. `most`: see `past`. Returns how much of it gets by, and what the air on its way took: a power of e. `light_goes` in
/// lightway.rs is the same walk. Written out and not by `cell_at`: most of what a frame costs is spent here.
fn passes(a: vec3f, b: vec3f, most: f32) -> vec2f {
    let d = b - a;
    let len = max(length(d.xy), 1e-3); let whole = length(d);
    let wide = g.disc.w > 0.5; let airy = g.air.x > 0.0; let misty = g.fall.z > 0.0;
    var t = vec2i(floor(a.xy));
    let e = vec2i(floor(b.xy)); let from_t = t;
    let own = tile_at(t);
    let grace = select(0.0, 1.05 / len, own.r > 0.5);
    let inv = 1.0 / max(abs(d.xy), vec2f(1e-5));
    let st = select(vec2i(-1), vec2i(1), d.xy > vec2f(0.0));
    let f = a.xy - vec2f(t);
    var next = select(f, 1.0 - f, d.xy > vec2f(0.0)) * inv;
    var left = 1.0; var took = 0.0; var last = 0.0; var here = own;
    // Mist lies on the ground, which is asked for at both ends and not at every step.
    var on = vec2f(0.0); if (misty) { on = vec2f(foot(t), foot(e)); }
    // From the leaf of a shut door light goes along it, over the door's other tiles, as long as it stays on one side of its middle.
    let side = (a.xy - vec2f(t) - 0.5) * (b.xy - vec2f(t) - 0.5);
    var leaf = false;
    if (own.r < 0.5) {
        let mid = vec2f(t) + 0.5 - a.xy;
        let by = own.g > 0.0 && length(mid) > 0.46;
        var h = vec2f(0.0, own.b * 8.0);
        if (wide) { h = high(t, 0); }
        leaf = a.z > h.y + 0.05 && h.y < 7.9;
        // The far side of a pillar's own tile is in its shadow too.
        if (by && a.z < h.x + own.g * 8.0) { left = past(mid, d, a.z, h.x + own.g * 8.0, most); }
    }
    for (var i = 0; i < 40; i++) {
        // The tile we are in, up to where the way leaves it.
        let leaves = min(min(next.x, next.y), 1.0);
        let mid_z = a.z + d.z * (last + leaves) * 0.5;
        if (airy) { took += takes_in(here, t, mid_z) * (leaves - last) * whole; }
        if (misty) { took += mist_at(mid_z, mix(on.x, on.y, (last + leaves) * 0.5)) * (leaves - last) * whole; }
        last = leaves;
        if (t.x == e.x && t.y == e.y) { return vec2f(left, took); }
        var u = next.x;
        if (next.x < next.y) { t.x += st.x; next.x += inv.x; } else { u = next.y; t.y += st.y; next.y += inv.y; }
        if (u >= 1.0) { return vec2f(left, took); }
        if (u <= grace) { if (airy) { here = tile_at(t); } continue; }
        let o = tile_at(t);
        here = o;
        let z = a.z + d.z * u; let z_out = a.z + d.z * min(min(next.x, next.y), 1.0);
        var top = o.b * 8.0 + 0.05; var stuff = o.g * 8.0;
        if (wide) {
            // Of what is solid the top, of what is open the ground and the ceiling: one call, for each is written out in full.
            let h = high(t, select(0, 1, o.r > 0.5));
            if (o.r > 0.5) { if (g.sun.w < 0.5 || z < h.x) { return vec2f(0.0); } continue; }
            // A rise in the ground is in the way too.
            if (z < h.x - 0.45) { return vec2f(0.0); }
            top = h.y + 0.05; stuff += h.x;
        }
        else if (o.r > 0.5) { if (g.sun.w < 0.5 || z < o.a * 8.0 - 2.0) { return vec2f(0.0); } continue; }
        if (z > top || z_out > top) {
            if (leaf && ((t.y == from_t.y && side.y > 0.0) || (t.x == from_t.x && side.x > 0.0))) { continue; }
            return vec2f(0.0);
        }
        if (o.g > 0.0) {
            left *= past(vec2f(t) + 0.5 - a.xy, d, a.z, stuff, most);
            if (left < 0.01) { return vec2f(0.0); }
        }
    }
    return vec2f(0.0);
}
/// For `past`: the lamp in the hand, which is told by the sign of its color.a, and every other.
fn most_of(a: f32) -> f32 { return select(9.0, 0.14, a < 0.0); }
fn reach(a: vec3f, b: vec3f, most: f32) -> f32 { return passes(a, b, most).x; }

// --- under a sky
/// Rock is not square to its tile, and what is far off is not known to a hair: a point of a face may lie in the stone. Then the point
/// to ask about is a little nearer to the eye.
fn outside(p: vec3f) -> vec3f {
    let c = cell_at(vec2i(floor(p.xy)));
    if (!c.solid || p.z > c.over - c.slack) { return p; }
    let to = g.eye.xyz - p;
    return p + to * min(0.45 / max(length(to.xy), 0.01), 1.0);
}
/// Whether the sun gets to a point: over the tops of what is solid, and not through a roof.
fn sunlit(at: vec3f, to: vec3f) -> f32 {
    let p = outside(at);
    var t = vec2i(floor(p.xy));
    let here = cell_at(t);
    // Under a roof, light only comes in at the side.
    let in_ = !here.solid && here.ceil < 90.0 && p.z < here.ceil;
    let inv = 1.0 / max(abs(to.xy), vec2f(1e-4));
    let st = select(vec2i(-1), vec2i(1), to.xy > vec2f(0.0));
    let f = p.xy - vec2f(t);
    var next = select(f, 1.0 - f, to.xy > vec2f(0.0)) * inv;
    var under = in_;
    var u = 0.0;
    for (var i = 0; i < 36; i++) {
        if (under) { let c = cell_at(t).ceil; if (p.z + to.z * min(next.x, next.y) > c) { return 0.0; } }
        if (next.x < next.y) { t.x += st.x; u = next.x; next.x += inv.x; } else { t.y += st.y; u = next.y; next.y += inv.y; }
        let z = p.z + to.z * u;
        if (z > g.moon.w) { return 1.0; }
        let o = cell_at(t);
        if (o.solid) { if (z < o.over - o.slack) { return 0.0; } under = false; continue; }
        if (z < o.ground - 0.45) { return 0.0; }
        if (o.ceil < 90.0) {
            if (z < o.ceil) { under = true; } else if (z < o.over) { return 0.0; } else { under = false; }
        } else { under = false; }
        if (o.stuff > 0.0) {
            let c = vec2f(t) + 0.5 - p.xy;
            let k = dot(c, to.xy) / max(dot(to.xy, to.xy), 1e-4);
            if (k > 0.0 && length(c - to.xy * k) < 0.35 && p.z + to.z * k < o.stuff) { return 0.0; }
        }
    }
    return 1.0;
}
/// How much of the sky is over a point, 0 to 1: day comes some way in under a roof and dies there.
fn opened(at: vec3f) -> f32 {
    let p = outside(at);
    var much = 0.0;
    for (var k = 0; k < 9; k++) {
        let q = p.xy + vec2f(f32(k % 3) - 1.0, f32(k / 3) - 1.0) * 1.6;
        let o = cell_at(vec2i(floor(q)));
        if (o.solid) { much += select(0.25, 1.0, p.z > o.over - 0.08 - o.slack); }
        else if (o.ceil > 90.0 || p.z > o.ceil + 0.1) { much += 1.0; }
    }
    much /= 9.0;
    let here = cell_at(vec2i(floor(p.xy)));
    if (!here.solid && here.ceil < 90.0 && p.z <= here.ceil + 0.1) { return much * much * 1.2; }
    return 0.45 + 0.55 * much;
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
/// How wrong things are, 0 to 1: at a point of the land, and in the sky that way out from the eye.
/// How warm the ground is from below, 0 to 1: no snow lies there and no rime.
fn hearth(p: vec2f) -> f32 { return step(0.01, g.warmth.z) * (1.0 - smoothstep(0.7, 1.0, distance(p, g.warmth.xy) / max(g.warmth.z, 0.01) + 0.25 * (noise(p * 1.3) - 0.5))); }
fn blight_at(p: vec2f) -> f32 { return 0.0; }
fn blight_toward(way: vec3f) -> f32 { return 0.0; }
/// What was green, by the time of the year: straw when it has been cold for days, but not on warm ground (`World::green_fresh`).
fn faded(c: vec3f, p: vec2f, fine: f32, k: f32, b: f32) -> vec3f {
    let fresh = max(g.warmth.w, 0.85 * hearth(p));
    let straw = mix(mix(tint(DRY_DARK, b), tint(LITTER_DARK, b), 0.6), mix(tint(DRY_LIGHT, b), tint(LITTER_LIGHT, b), 0.45), k).rgb;
    return mix(straw, c, smoothstep(0.0, 1.0, clamp(fresh * 1.5 - 0.25 + (fine - 0.5) * 0.5, 0.0, 1.0)));
}
/// What a meadow is coloured like at a point, for the ground and for the blades on it: lush in the hollows, yellower where it is
/// dry. `fine` is a throw for the pixel or the blade, `k` from its dark tone to its light one.
fn meadow(at: vec2f, fine: f32, k: f32, b: f32) -> vec3f {
    let broad = noise(at * 0.17 + 5.0) + 0.35 * (noise(at * 0.05 + 31.0) - 0.5);
    let dry = floor(clamp((broad - 0.52) * 2.8 + (fine - 0.5) * 0.5, 0.0, 1.0) * 4.0 + 0.2) / 4.0;
    let lush = floor(clamp((0.46 - broad) * 3.2 + (fine - 0.5) * 0.5, 0.0, 1.0) * 4.0 + 0.2) / 4.0;
    let dark = mix(mix(tint(MEADOW_DARK, b), tint(LUSH_DARK, b), lush), tint(DRY_DARK, b), dry);
    let light = mix(mix(tint(MEADOW_LIGHT, b), tint(LUSH_LIGHT, b), lush), tint(DRY_LIGHT, b), dry);
    return faded(mix(dark, light, k).rgb, at, fine, k, b);
}
/// In so many steps, with the dither only close to where one ends and the next begins: flat tones, and a woven edge.
fn stepped(v: f32, steps: f32, dots: f32) -> f32 {
    let x = v * steps;
    return (floor(x) + select(0.0, 1.0, clamp((fract(x) - 0.5) * 1.8 + 0.5, 0.0, 1.0) > dots)) / steps;
}
