// Close weapons and hands share depth, material normals and lights with the figure holding it.
struct In {
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) local: vec3f,
    @location(3) color: vec4f,
    @location(4) depth: f32,
    @location(5) base: u32,
}
struct Mid {
    @builtin(position) clip: vec4f,
    @location(0) normal: vec3f,
    @location(1) z: f32,
    @location(2) local: vec3f,
    @location(3) color: vec4f,
    @location(4) view: vec3f,
    // A face is all of one stuff, or between two of them it would pass through a third.
    @location(5) @interpolate(flat, either) lies: f32,
}
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }
/// The same of a weapon that strikes, with the line of its blow.
struct Struck {
    @builtin(position) clip: vec4f,
    @location(0) normal: vec3f,
    @location(1) z: f32,
    @location(2) local: vec3f,
    @location(3) color: vec4f,
    @location(4) view: vec3f,
    @location(5) @interpolate(flat, either) lies: f32,
    @location(6) @interpolate(flat, either) hand: vec4f,
    // And how much of all this counts.
    @location(7) @interpolate(flat, either) tip: vec4f,
    @location(8) @interpolate(flat, either) own: f32,
}
struct Sunk { @location(0) color: vec4f, @location(1) shape: vec4f, @builtin(frag_depth) depth: f32 }

/// Where the corners are of the faces that a weapon was made with, two texels to each: place and depth, normal. Before them stands how its
/// blade is longer and what it strikes, as `cut.rs` has it. A corner whose depth is less than nothing lies between three of them.
@group(2) @binding(0) var posed: texture_2d<f32>;
const HEAD: u32 = 6u;
fn told_at(i: u32) -> vec4f { return textureLoad(posed, vec2i(i32(i & 2047u), i32(i >> 11u)), 0); }

/// `Grown::lays` in `weapon_mesh.rs`.
const BLADE_LONG: f32 = 1.0;
const TAPER = array<vec2f, 6>(vec2f(0.0, 1.0), vec2f(0.105, 0.94), vec2f(0.385, 0.81), vec2f(0.656, 0.67), vec2f(0.836, 0.69), vec2f(0.946, 1.0));
fn piece(at: f32, a: vec2f, b: vec2f) -> f32 { return (b.y - a.y) * clamp((at - a.x) / (b.x - a.x), 0.0, 1.0); }
fn tapers(at: f32) -> f32 {
    return 1.0 + piece(at, TAPER[0], TAPER[1]) + piece(at, TAPER[1], TAPER[2]) + piece(at, TAPER[2], TAPER[3]) + piece(at, TAPER[3], TAPER[4]) + piece(at, TAPER[4], TAPER[5]);
}
struct Laid { at: vec3f, normal: vec3f }
fn lays(base: u32, at: vec3f, normal: vec3f) -> Laid {
    let start = told_at(base); let way = told_at(base + 1u); let side = told_at(base + 2u).xyz; let bent = told_at(base + 3u).xyz;
    let d = at - start.xyz;
    let long = dot(way.xyz, way.xyz);
    let far = dot(d, way.xyz) / long;
    if (far <= 0.0) { return Laid(at, normal); }
    let slim = side * (dot(d, side) / dot(side, side) * (tapers(far / BLADE_LONG) - 1.0));
    let out = far / way.w;
    return Laid(at + way.xyz * (far * start.w) + slim + bent * (out * out), normalize(normal - way.xyz * (dot(normal, way.xyz) * (start.w / (1.0 + start.w) / long))));
}

/// `Line::sinks` in `weapon_mesh.rs`: an edge is drawn as far off as the rules have it touch somebody there. That is no even slope, and so it is
/// reckoned for each pixel: laid evenly between the corners of a face, what lies close behind another part would cut through it.
const ARM: f32 = 0.4;
const GIVES: f32 = 0.35;
const BEFORE: f32 = 0.1;
const ROOT: f32 = 0.2;
fn sinks(hand: vec4f, tip: vec3f, share: f32, d: vec3f, z: f32, own: f32) -> f32 {
    if (z <= BEFORE) { return own; }
    let a = vec2f(dot(d, g.right.xyz), dot(d, g.up.xyz)) / z;
    let to = tip.xy - hand.xy;
    let on = clamp(dot(a - hand.xy, to) / max(dot(to, to), 1e-4), 0.0, 1.0);
    let line = 1.0 / ((1.0 - on) / hand.z + on / tip.z);
    let reaches = (ARM + (hand.w + GIVES - ARM) * on) / sqrt(1.0 + dot(a, a));
    let shown = max(reaches + z - line, g.size.z);
    // Never nearer than at rest, or all of it would be equally deep there.
    let depth = max((1.0 - g.size.z / shown) / (1.0 - g.size.z / z), own);
    return own + (depth - own) * share * smoothstep(0.0, ROOT, on);
}

fn scale() -> f32 { return g.fwd.w / (g.fwd.w - g.size.z); }

fn put(one: In) -> Mid {
    var v = one;
    if (v.depth < 0.0) {
        let i = v.base + HEAD + u32(v.at.x) * 2u;
        let share = vec3f(v.at.y, v.at.z, 1.0 - v.at.y - v.at.z);
        let a = told_at(i); let b = told_at(i + 2u); let c = told_at(i + 4u);
        let an = told_at(i + 1u).xyz; let bn = told_at(i + 3u).xyz; let cn = told_at(i + 5u).xyz;
        v.at = a.xyz * share.x + b.xyz * share.y + c.xyz * share.z;
        v.normal = an * share.x + bn * share.y + cn * share.z;
        if (told_at(v.base + 2u).w > 0.0) {
            // Of a longer blade only what looks at the eye is left: see `Grown::grow`.
            let x = lays(v.base, a.xyz, an); let y = lays(v.base, b.xyz, bn); let z = lays(v.base, c.xyz, cn);
            let n = cross(y.at - x.at, z.at - x.at);
            if (dot(n, g.eye.xyz - x.at) * dot(n, x.normal + y.normal + z.normal) < 0.0) { var none: Mid; none.clip = vec4f(0.0, 0.0, 0.0, 1.0); return none; }
            let laid = lays(v.base, v.at, v.normal);
            v.at = laid.at; v.normal = laid.normal;
        }
        v.depth = a.w;
    }
    let d = v.at - g.eye.xyz;
    let z = dot(d, g.fwd.xyz);
    var o: Mid;
    o.clip = vec4f(dot(d, g.right.xyz) / g.right.w, dot(d, g.up.xyz) / g.up.w, (z - g.size.z) * scale() * v.depth, z);
    o.normal = v.normal;
    o.z = z;
    o.local = v.local;
    o.lies = floor(v.color.a * 0.5);
    o.color = vec4f(v.color.rgb, v.color.a - o.lies * 2.0);
    o.view = -d;
    return o;
}
@vertex fn vs(one: In) -> Mid { return put(one); }
@vertex fn vs_struck(one: In) -> Struck {
    let m = put(one);
    let hand = told_at(one.base + 4u);
    let tip = vec4f(told_at(one.base + 5u).xyz, told_at(one.base + 3u).w);
    return Struck(m.clip, m.normal, m.z, m.local, m.color, m.view, m.lies, hand, tip, told_at(one.base + HEAD + u32(one.at.x) * 2u).w);
}

/// `Lies` in `gem_matter::looks`: how a stuff is made within a grain. The bank says which, and `own.rs` puts it before the gloss.
const THREADS: f32 = 1.0;
const FIBRES: f32 = 2.0;
const DRAWN: f32 = 3.0;
const CREASED: f32 = 4.0;
/// So many threads, rings and layers go to a unit of the mesh's own space, and so much darker is the seam between two of them. A hide
/// has its own measure.
const FINE: vec3f = vec3f(46.0, 210.0, 330.0);
const DEEP: vec3f = vec3f(0.24, 0.26, 0.055);
/// Where the heart of the tree was that a haft was split from, across it, and how much it leans from there to a unit along.
const HEART: vec2f = vec2f(0.031, -0.047);
const LEANS: vec2f = vec2f(0.021, 0.013);
/// By how many rings or layers one lies higher where the grains about it are as light as can be.
const HEAVES: f32 = 7.0;

/// How high a thread is over the seams at its two sides, 0 to 1.
fn back_of(x: f32) -> f32 { return 1.0 - 4.0 * (x - round(x)) * (x - round(x)); }
/// What is finer than two pixels is not seen by itself, but as what it comes to.
fn told(high: f32, mean: f32, wide: f32) -> f32 { return mix(high, mean, smoothstep(0.25, 0.6, wide)); }

/// How often the skin of a hide folds in a unit of its own space, how often there is a pore, and how much darker both are.
const HIDE: vec2f = vec2f(11.0, 13.0);
const FOLDS: vec2f = vec2f(0.24, 0.16);
/// How light a hide is there. It folds where three waves come to nothing together, and across that where three others do: none of them has the
/// way or the length of another, so no fold is straight, none comes again, and what they leave between them is a grain of leather.
/// `wide`: how much of a unit a pixel is.
fn hide(p: vec3f, wide: f32) -> f32 {
    let a = p * HIDE.x * 6.2832;
    let bent = a + 0.8 * sin(a.yzx * 0.37 + vec3f(0.4, 2.1, 4.4));
    let along = sin(dot(bent, vec3f(0.83, 0.41, -0.37))) + sin(dot(bent, vec3f(-0.52, 0.77, 0.29))) + sin(dot(bent, vec3f(0.31, -0.45, 0.93)));
    let across = sin(dot(bent, vec3f(0.67, -0.71, 0.33))) + sin(dot(bent, vec3f(0.39, 0.61, 0.87))) + sin(dot(bent, vec3f(-0.91, -0.23, 0.57)));
    let back = min(abs(along), abs(across));
    let b = p * HIDE.y * 6.2832 + sin(bent.zxy * 0.7);
    let pore = smoothstep(0.2, 0.8, sin(b.x + 0.7 * b.y) * sin(b.y - 0.6 * b.z) * sin(b.z + 0.8 * b.x));
    return 1.0 - FOLDS.x * (1.0 - told(smoothstep(0.0, 1.2, back), 0.45, wide * HIDE.x)) - FOLDS.y * told(pore, 0.1, wide * HIDE.y);
}

@fragment fn fs(m: Mid) -> Surface { return made(m); }
@fragment fn fs_struck(s: Struck) -> Sunk {
    let m = made(Mid(s.clip, s.normal, s.z, s.local, s.color, s.view, s.lies));
    let own = sinks(s.hand, s.tip.xyz, s.tip.w, -s.view, s.z, s.own);
    return Sunk(m.color, m.shape, clamp((1.0 - g.size.z / s.z) * scale() * own, 0.0, 1.0));
}
fn made(m: Mid) -> Surface {
    let lies = m.lies;
    let shine = m.color.a;
    // The two ways along the face it is on.
    let p = m.local;
    let away = abs(cross(dpdx(p), dpdy(p)));
    let q = select(select(p.xz, p.yz, away.x > away.y), p.xy, away.z > max(away.x, away.y));
    // The grains that are lighter lie higher, and carry what is in them along.
    let heave = luma(m.color.rgb) * HEAVES;
    let ring = length(p.xy - HEART - LEANS * p.z) * FINE.y + heave;
    let layer = (p.y + 0.12 * p.x) * FINE.z + heave * 0.3;
    let thread = q * FINE.x;
    let wide = vec3f(max(fwidth(thread.x), fwidth(thread.y)), fwidth(ring), fwidth(layer));
    let far = length(fwidth(p));
    var high = 1.0; var deep = 0.0;
    if (lies == THREADS) {
        // Over two and under one, a thread further on in each row.
        let k = vec2i(round(thread));
        let over = ((k.x + k.y) % 3 + 3) % 3 != 0;
        high = told(select(back_of(thread.x), back_of(thread.y), over), 0.67, wide.x); deep = DEEP.x;
    } else if (lies == FIBRES) {
        high = told(back_of(ring), 0.67, wide.y); deep = DEEP.y;
    } else if (lies == DRAWN) {
        high = told(back_of(layer), 0.67, wide.z); deep = DEEP.z;
    } else if (lies == CREASED) {
        high = hide(p, far); deep = 1.0;
    }
    let seam = 1.0 - deep * (1.0 - high);
    let n = normalize(select(-m.normal, m.normal, dot(m.normal, m.view) >= 0.0));
    let color = to_linear(m.color.rgb * seam);
    return Surface(vec4f(color * 0.85, pack_alpha(0.0, shine * seam)), pack_shape(n, m.z));
}
