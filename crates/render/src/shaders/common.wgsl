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
    air: vec4f,    // how thickly smoke is to be drawn, 0 when there is none; the time it drifts by; how far the wind has carried the clouds, in tiles
    // The sky, where there is one (sky.rs): all nothing below ground.
    sun: vec4f,      // which way the light comes from; 1 if there is a sky at all
    sunlight: vec4f, // its colour; how much of the sky is cloud
    fill: vec4f,     // light from everywhere else up there; how many stars there are to see
    zenith: vec4f,   // the sky overhead; how high the sea stands
    horizon: vec4f,  // and all round; the time clouds go by
    disc: vec4f,     // which way the sun is
    moon: vec4f,     // and the moon
    // The weather over the land (grass.rs): all nothing under a roof's floor and under a lens.
    wind: vec4f,     // which way it blows and how fast; how fast; how far its gusts have come
    fall: vec4f,     // rain, snow and mist, 0 to 1 each; how deep snow lies
    soak: vec4f,     // how wet the ground is; lightning; -; how much of the day it is
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var atlas_color: texture_2d<f32>;
@group(0) @binding(2) var atlas_aux: texture_2d<f32>;
// What lies on the floor, cell by cell; a row of what each stuff looks like (pools.rs); then the tiles, r: solid if over a half, else smoke under the ceiling,
// g: furniture's height / 8, b: height of the opening overhead / 8.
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

/// How thick the smoke is at a point, 0 to 1. It hangs under the ceiling and comes lower the more of it there is.
fn smoke_at(p: vec3f) -> f32 {
    let c = p.xy - 0.5; let i = vec2i(floor(c)); let f = c - floor(c);
    let a = tile_at(i); let b = tile_at(i + vec2i(1, 0)); let d = tile_at(i + vec2i(0, 1)); let e = tile_at(i + vec2i(1, 1));
    let near = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    let open = step(vec4f(a.r, b.r, d.r, e.r), vec4f(0.5)) * near;
    let much = dot(open, vec4f(a.r, b.r, d.r, e.r)) * 2.2 / max(dot(open, vec4f(1.0)), 0.05);
    let under = tile_at(vec2i(floor(p.xy))).b * 8.0 - p.z;
    let thick = much * much;
    return thick * (1.0 - smoothstep(0.25 + 0.9 * much, 0.7 + 1.9 * much, under));
}

/// How much light gets from b to a: a walk over the tile grid, the one the rules use (`nav::clear`), with height added:
/// a ray also has to pass under every lintel, under a door that is only part way up, and over low furniture.
fn reach(a: vec3f, b: vec3f) -> f32 {
    let d = b - a;
    let len = max(length(d.xy), 1e-3);
    var t = vec2i(floor(a.xy));
    let e = vec2i(floor(b.xy));
    let grace = select(0.0, 1.05 / len, tile_at(t).r > 0.5);
    let inv = 1.0 / max(abs(d.xy), vec2f(1e-5));
    let st = select(vec2i(-1), vec2i(1), d.xy > vec2f(0.0));
    let f = a.xy - vec2f(t);
    var next = select(f, 1.0 - f, d.xy > vec2f(0.0)) * inv;
    // The far side of a pillar's own tile is in its shadow too.
    let own = tile_at(t);
    let mid = vec2f(t) + 0.5 - a.xy;
    if (own.g > 0.0 && length(mid) > 0.46 && a.z < own.g * 8.0) {
        let k = dot(mid, d.xy) / (len * len);
        if (k > 0.0 && k < 1.0 && length(mid - d.xy * k) < 0.35) { return 0.0; }
    }
    for (var i = 0; i < 40; i++) {
        if (t.x == e.x && t.y == e.y) { return 1.0; }
        var u = next.x;
        if (next.x < next.y) { t.x += st.x; next.x += inv.x; } else { u = next.y; t.y += st.y; next.y += inv.y; }
        if (u >= 1.0) { return 1.0; }
        let o = tile_at(t);
        if (u <= grace) { continue; }
        if (o.r > 0.5) { if (g.sun.w < 0.5 || a.z + d.z * u < o.a * 8.0 - 2.0) { return 0.0; } continue; }
        let out_u = min(min(next.x, next.y), 1.0);
        let top = o.b * 8.0 + 0.05;
        if (a.z + d.z * u > top || a.z + d.z * out_u > top) { return 0.0; }
        if (o.g > 0.0) {
            let c = vec2f(t) + 0.5 - a.xy;
            let k = dot(c, d.xy) / (len * len);
            if (k > 0.0 && k < 1.0 && length(c - d.xy * k) < 0.35 && a.z + d.z * k < o.g * 8.0) { return 0.0; }
        }
    }
    return 0.0;
}

// --- under a sky
/// Whether the sun gets to a point: over the tops of what is solid, and not through a roof.
fn sunlit(p: vec3f, to: vec3f) -> f32 {
    var t = vec2i(floor(p.xy));
    let here = tile_at(t);
    // Under a roof, light only comes in at the side.
    let in_ = here.r < 0.5 && here.b < 0.99 && p.z < here.b * 8.0;
    let inv = 1.0 / max(abs(to.xy), vec2f(1e-4));
    let st = select(vec2i(-1), vec2i(1), to.xy > vec2f(0.0));
    let f = p.xy - vec2f(t);
    var next = select(f, 1.0 - f, to.xy > vec2f(0.0)) * inv;
    var under = in_;
    var u = 0.0;
    for (var i = 0; i < 36; i++) {
        if (under) { let c = tile_at(t).b * 8.0; if (p.z + to.z * min(next.x, next.y) > c) { return 0.0; } }
        if (next.x < next.y) { t.x += st.x; u = next.x; next.x += inv.x; } else { t.y += st.y; u = next.y; next.y += inv.y; }
        let z = p.z + to.z * u;
        if (z > 6.0) { return 1.0; }
        let o = tile_at(t);
        if (o.r > 0.5) { if (z < o.a * 8.0 - 2.0 - 0.02) { return 0.0; } under = false; continue; }
        if (o.b < 0.99) {
            if (z < o.b * 8.0) { under = true; } else if (z < o.a * 8.0 - 2.0) { return 0.0; } else { under = false; }
        } else { under = false; }
        if (o.g > 0.0) {
            let c = vec2f(t) + 0.5 - p.xy;
            let k = dot(c, to.xy) / max(dot(to.xy, to.xy), 1e-4);
            if (k > 0.0 && length(c - to.xy * k) < 0.35 && p.z + to.z * k < o.g * 8.0) { return 0.0; }
        }
    }
    return 1.0;
}
/// How much of the sky is over a point, 0 to 1: day comes some way in under a roof and dies there.
fn opened(p: vec3f) -> f32 {
    var much = 0.0;
    for (var k = 0; k < 9; k++) {
        let q = p.xy + vec2f(f32(k % 3) - 1.0, f32(k / 3) - 1.0) * 1.6;
        let o = tile_at(vec2i(floor(q)));
        if (o.r > 0.5) { much += select(0.25, 1.0, p.z > o.a * 8.0 - 2.1); }
        else if (o.b > 0.99 || p.z > o.b * 8.0 + 0.1) { much += 1.0; }
    }
    much /= 9.0;
    let here = tile_at(vec2i(floor(p.xy)));
    if (here.r < 0.5 && here.b < 0.99 && p.z <= here.b * 8.0 + 0.1) { return much * much * 1.2; }
    return 0.45 + 0.55 * much;
}
// --- clouds: grains of water a few tiles across, in a grid that goes with the wind (clouds.rs, here and in the rules)
const PUFF: f32 = 3.0;
const LOFT: f32 = 44.0;
const LAYERS: i32 = 14;
const CLOUDS: i32 = 769; // the row of the ground's picture where they begin
/// Half a column, four bits to a grain: 0 for none, else its tone and one.
fn grains_at(c: vec3i) -> u32 {
    let t = vec4u(textureLoad(ground, vec2i((c.x & 127) * 2 + (c.z >> 3u), CLOUDS + (c.y & 127)), 0) * 255.0 + 0.5);
    return t.x | (t.y << 8u) | (t.z << 16u) | (t.w << 24u);
}
/// What a cloud looks like, from the dark of a heavy underside, 0, to full sun, 1.
fn cloud_tint(v: f32) -> vec3f {
    let day = clamp(luma(g.fill.rgb) * 1.7, 0.05, 1.0);
    let sun = mix(vec3f(1.0, 0.98, 0.94), g.sunlight.rgb / max(luma(g.sunlight.rgb), 0.01), 0.35) * 1.12;
    return mix(mix(vec3f(0.25, 0.32, 0.54), vec3f(0.42, 0.52, 0.78), min(v * 3.6, 1.0)), sun, clamp((v - 0.28) / 0.55, 0.0, 1.0)) * day;
}
/// The clouds in a direction, before what is behind them.
fn clouded(way: vec3f, under: vec3f, dots: f32) -> vec3f {
    if (way.z < 0.03) { return under; }
    let near = (LOFT - g.eye.z) / way.z;
    let most = min(near + PUFF * f32(LAYERS) / way.z, 400.0);
    if (near > most) { return under; }
    let from_ = vec3f(g.eye.xy + way.xy * near - g.air.zw, 0.0) / PUFF;
    var cell = vec3i(vec2i(floor(from_.xy)), 0);
    let st = select(vec3i(-1), vec3i(1), way > vec3f(0.0));
    let inv = 1.0 / max(abs(way), vec3f(1e-4));
    let f = from_ - floor(from_);
    var next = select(f, 1.0 - f, way > vec3f(0.0)) * inv;
    var t = 0.0;
    for (var i = 0; i < 200; i++) {
        let tone = (grains_at(cell) >> (u32(cell.z & 7) * 4u)) & 15u;
        if (tone > 0u) {
            // A grain is a ball a little too big for its place, cut off where the next one begins.
            let o = vec3f(cell) + 0.5 - from_; let k = dot(o, way);
            let d = 0.5476 - (dot(o, o) - k * k);
            if (d > 0.0) {
                let at = from_ + way * (k - sqrt(d)); let n = normalize(at - vec3f(cell) - 0.5);
                // Whole tones, and between two of them a narrow belt where both lie mixed, by the grain's own texels.
                let u = clamp(f32(tone - 1u) / 14.0 + 0.2 * dot(n, g.sun.xyz) - 0.06, 0.0, 1.0) * 6.0;
                let mixed = clamp((fract(u) - 0.5) * 2.6 + 0.5, 0.0, 1.0) > bayer3(vec3i(floor(at * 4.0 + n * 0.02)));
                let far = near + t * PUFF;
                return mix(under, cloud_tint((floor(u) + select(0.0, 1.0, mixed)) / 6.0), floor((1.0 - smoothstep(150.0, 400.0, far)) * 8.0 + dots) / 8.0);
            }
        }
        if (next.x < next.y && next.x < next.z) { t = next.x; next.x += inv.x; cell.x += st.x; }
        else if (next.y < next.z) { t = next.y; next.y += inv.y; cell.y += st.y; }
        else { t = next.z; next.z += inv.z; cell.z += 1; }
        if (cell.z >= LAYERS || near + t * PUFF > most) { break; }
    }
    return under;
}
/// How much of the sun gets past the clouds to a point of the land: 1 for all of it.
fn cloud_shade(p: vec3f) -> f32 {
    let to = g.sun.xyz / max(g.sun.z, 0.2);
    // The rim of a shadow is mixed, as the steps of light are.
    let rim = (bayer(vec2i(floor(p.xy * 8.0))) - 0.5) * PUFF * 0.8;
    let at = (p.xy + to.xy * (LOFT + PUFF - p.z) + rim - g.air.zw) / PUFF;
    return select(1.0, 0.42, grains_at(vec3i(vec2i(floor(at)), 0)) != 0u);
}
/// The sky in a direction, and what is so far off that it is only a shape against it.
fn heavens(way: vec3f, dots: f32) -> vec3f {
    let up = max(way.z, 0.0);
    var c = mix(g.horizon.rgb, g.zenith.rgb, floor(pow(up, 0.55) * 14.0 + dots) / 14.0);
    let s = dot(way, g.disc.xyz); let m = dot(way, g.moon.xyz);
    let day = luma(g.sunlight.rgb);
    if (g.fill.w > 0.01 && way.z > 0.0) {
        let q = floor(vec2f(atan2(way.y, way.x) * 90.0, way.z * 130.0));
        let h = hash(q);
        if (h > 0.988) { c += vec3f(0.55, 0.62, 0.8) * g.fill.w * (h - 0.985) * 60.0 * smoothstep(0.02, 0.25, way.z); }
    }
    c += g.horizon.rgb * vec3f(1.0, 0.75, 0.5) * floor(pow(max(s, 0.0), 24.0) * 5.0 + dots) / 5.0 * 0.35 * step(-0.12, g.disc.z);
    if (s > 0.9988) { c = vec3f(5.0, 4.2, 2.9); }
    if (m > 0.9990) { let k = noise(way.xy * 90.0 + 4.0); c = vec3f(0.78, 0.84, 0.95) * (0.75 + 0.5 * step(0.45, k)) * (0.35 + 0.65 * step(0.1, g.fill.w)); }
    c = clouded(way, c, dots);
    // Mountains to the north and the west; to the south and the east a few islands.
    let round = atan2(way.y, way.x);
    let land = clamp(0.5 - 0.75 * (way.x * 0.6 + way.y) / max(length(way.xy), 0.01), 0.0, 1.0);
    let flat_ = way.z / max(length(way.xy), 0.01);
    for (var k = 0; k < 2; k++) {
        let f = f32(k);
        let r = round * (9.0 - 3.0 * f) + f * 40.0 + 100.0;
        let high = (noise(vec2f(r, f)) * 0.66 + noise(vec2f(r * 2.7, f + 9.0)) * 0.26 + noise(vec2f(r * 9.0, f + 3.0)) * 0.08) * mix(0.03, 0.46 - 0.2 * f, land) - mix(0.022, 0.05, land);
        if (flat_ < high && flat_ > -0.02) {
            // Snow lies from a line that wanders, further down in the gullies, and thins out towards it.
            let gully = noise(vec2f(r * 6.0 + flat_ * 9.0, f + 21.0));
            let line = 0.15 + 0.1 * noise(vec2f(r * 1.3, f + 15.0)) + 0.1 * gully;
            let snow = floor(clamp((flat_ - line) * 14.0, 0.0, 1.0) * 3.0 + dots) / 3.0 * (0.55 + 0.35 * gully);
            let rock = mix(g.fill.rgb * vec3f(0.2, 0.25, 0.32) + g.sunlight.rgb * 0.035, g.fill.rgb * 0.8 + g.sunlight.rgb * 0.16, snow);
            c = mix(rock, g.horizon.rgb, 0.5 - 0.22 * f + 0.3 * clamp(1.0 - flat_ * 6.0, 0.0, 1.0));
        }
    }
    return c;
}
/// All that is not land: the sky, and the sea out to where they meet.
fn beyond(eye: vec3f, way: vec3f, dots: f32) -> vec3f {
    if (way.z >= -0.0015) { return heavens(way, dots); }
    let far = (eye.z - g.zenith.w) / -way.z;
    let p = eye.xy + way.xy * far;
    let small = 1.0 / (1.0 + far * 0.03);
    let wave = noise(p * vec2f(0.5, 1.1) * small + g.eye.w * vec2f(0.2, 0.35)) + 0.5 * noise(p * vec2f(1.7, 3.1) * small - g.eye.w * vec2f(0.3, 0.2));
    let slant = 1.0 - clamp(-way.z, 0.0, 1.0);
    var c = mix(g.fill.rgb * vec3f(0.03, 0.12, 0.17), mix(g.horizon.rgb, g.zenith.rgb, 0.45), slant * slant * slant * 0.75);
    c *= 0.8 + 0.12 * floor(wave * 4.0 + dots);
    let glint = max(dot(reflect(way, normalize(vec3f((wave - 0.75) * 0.3, (wave - 0.6) * 0.2, 1.0))), g.sun.xyz), 0.0);
    c += g.sunlight.rgb * step(0.975, glint) * 0.55;
    return mix(c, g.horizon.rgb, 1.0 - exp(-far * 0.004));
}
