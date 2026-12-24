// One picture poured into the next. Every pixel of the new picture is an instance that starts as some pixel of the old one;
// where it is at any moment is a formula of the time alone, so there is no state, and at the end each is exactly at home.
struct Pour {
    size: vec4f, // picture in pixels; pixels to a block; blocks across
    when: vec4f, // seconds in; seconds in all; manner; seed
    sink: vec4f, // where the old picture goes; where the new one comes from
    much: vec4f, // how dark the ether is between: 1 for a full pour; how far sources are shuffled; pixels of the picture to one of the game's; -
}
@group(2) @binding(0) var<uniform> e: Pour;
@group(2) @binding(1) var old_: texture_2d<f32>;
@group(2) @binding(2) var new_: texture_2d<f32>;
const ETHER: vec3f = vec3f(0.47, 0.94, 0.86);

struct Mid {
    @builtin(position) clip: vec4f, @location(0) local: vec2f, @location(1) @interpolate(flat, either) from_: vec2f, @location(2) @interpolate(flat, either) to: vec2f,
    @location(3) @interpolate(flat, either) dye: vec4f, // what it is tinted with on the way
    @location(4) @interpolate(flat, either) turn: f32,  // 0 the old colour, 1 the new
}
/// Where a pixel is and what has become of it.
struct Bit { at: vec2f, turn: f32, dye: vec4f, wide: f32 }

fn rnd(p: vec2f, k: f32) -> f32 { return hash(p + vec2f(k * 17.31 + e.when.w * 3.7, k * 5.93)); }
/// A way to flow that never piles up: round the hills of a noise field, never up them.
fn flow(p: vec2f) -> vec2f {
    let d = 0.35;
    return vec2f(noise(p + vec2f(0.0, d)) - noise(p - vec2f(0.0, d)), noise(p - vec2f(d, 0.0)) - noise(p + vec2f(d, 0.0))) * 2.4;
}
fn turned(v: vec2f, a: f32) -> vec2f { let s = sin(a); let c = cos(a); return vec2f(v.x * c - v.y * s, v.x * s + v.y * c); }
fn over(t: f32, start: f32, long: f32) -> f32 { return clamp((t - start) / long, 0.0, 1.0); }
fn soft(k: f32) -> f32 { return k * k * (3.0 - 2.0 * k); }
/// Arrives a little too far, and settles back.
fn back(k: f32, much: f32) -> f32 { let q = k - 1.0; return 1.0 + (much + 1.0) * q * q * q + much * q * q; }
fn hill(k: f32) -> f32 { return sin(clamp(k, 0.0, 1.0) * 3.14159265); }

/// The source of a block: rows slide round by an amount of their own, then columns do. Each step can be undone whatever
/// the size of the picture, so no two blocks ever share a source. Neighbours slide alike, which keeps shreds whole.
fn source(d: vec2f, n: vec2f, far: f32) -> vec2f {
    var c = d;
    c.x += floor((rnd(vec2f(floor(c.y / 3.0), 1.0), 1.0) - 0.5) * far * n.x); c.x -= floor(c.x / n.x) * n.x;
    c.y += floor((rnd(vec2f(floor(c.x / 3.0), 2.0), 2.0) - 0.5) * far * n.y); c.y -= floor(c.y / n.y) * n.y;
    return c;
}

/// Everything goes down a hole and comes out of it again: the lantern's flame, or the stair.
fn hole(s: vec2f, d: vec2f, t: f32, jit: vec4f, k: f32, stair: bool) -> Bit {
    var b: Bit;
    let a = e.sink.xy; let z = e.sink.zw;
    let big = length(e.size.xy) * 0.62;
    let squash = select(vec2f(1.0), vec2f(1.0, 1.7), stair);
    let v = (s - a) * squash; let w = (d - z) * squash;
    let stream = noise(s / (34.0 * k) + e.when.w);
    // In: near things go first, torn along the grain of the flow.
    let u = over(t, clamp(length(v) / big, 0.0, 1.0) * 0.26 + stream * 0.1 + jit.x * 0.03, 0.27);
    let fall = pow(u, select(2.6, 1.9, stair));
    let spin = select(1.5, 4.4, stair) * fall * (0.55 + 60.0 * k / (length(v) + 60.0 * k));
    let p = a + turned(v, spin) * (1.0 - fall) / squash + flow(s / (60.0 * k) + t * 1.5) * 46.0 * k * hill(u) * (0.4 + stream);
    // At the bottom it is a flame, or a throat, and never still.
    let turn = jit.y * TAU + t * (9.0 + 8.0 * jit.z);
    let tip = jit.w * jit.w;
    let sway = select(sin(t * 15.0 - tip * 4.0) * tip * 0.75, 0.0, stair);
    let lick = vec2f(cos(turn) * (1.0 - tip * 0.85) * (0.55 + 0.7 * noise(vec2f(tip * 3.0 + t * 7.0, e.when.w))) + sway, sin(turn) * 0.6 - tip * select(3.4, 0.2, stair) + 0.4) * k * mix(3.0, select(26.0, 12.0, stair), jit.z * jit.z) * (0.7 + 0.5 * hill((t - 0.25) / 0.5));
    // Out: shreds are thrown, and unwind as they slow.
    let grain = noise(d / (30.0 * k) - e.when.w);
    let o = over(t, 0.45 + clamp(length(w) / big, 0.0, 1.0) * 0.2 + grain * 0.08 + jit.x * 0.02, 0.25);
    let out_ = back(1.0 - pow(1.0 - o, 2.2), 0.7);
    let q = z + turned(w, select(-1.2, -3.0, stair) * (1.0 - out_)) * out_ / squash + flow(d / (52.0 * k) - t) * 40.0 * k * hill(o) * (0.3 + grain) + lick * (1.0 - smoothstep(0.0, 0.3, o));
    b.at = select(p + lick * smoothstep(0.75, 1.0, u), q, o > 0.0);
    b.turn = smoothstep(0.35, 0.8, o);
    let hot = smoothstep(0.45, 1.0, u) * (1.0 - smoothstep(0.05, 0.6, o));
    // Pixels in a flame are the flame: white at the wick, orange at the edge. Down the stair they only lose their light.
    let fire = mix(vec3f(0.93, 0.36, 0.08), vec3f(1.0, 0.86, 0.5), clamp(1.4 - jit.z * 1.6 + jit.w * 0.3, 0.0, 1.0));
    b.dye = select(vec4f(fire, hot * 0.92), vec4f(mix(vec3f(0.02, 0.05, 0.06), ETHER * 0.75, step(0.8, jit.z) * 0.8), hot * 0.85), stair);
    b.wide = 1.0;
    return b;
}

/// The hand lets go of the picture: it falls as sand from the wound outward, and what lies at the bottom climbs into the next.
fn bleed(s: vec2f, d: vec2f, t: f32, jit: vec4f, k: f32) -> Bit {
    var b: Bit;
    let v = s - e.sink.xy;
    let stream = noise(vec2f(s.x / (5.0 * k), s.y / (70.0 * k)) + e.when.w);
    let lost = clamp(length(v * vec2f(0.8, 1.0)) / (e.size.x * 0.56), 0.0, 1.0) * 0.27 + stream * 0.13 + jit.x * 0.02;
    let f = max(t - lost, 0.0);
    // How high the heap stands here, and where in it this grain lies.
    let heap = (14.0 + 44.0 * noise(vec2f(s.x / (46.0 * k), e.when.w)) + 5.0 * noise(vec2f(s.x / (9.0 * k), 3.0))) * k * smoothstep(0.15, 0.6, t);
    let rest = e.size.y - 1.0 - jit.y * heap;
    let y = min(s.y + f * f * 2700.0 * k * (0.75 + 0.5 * stream), max(rest, s.y));
    let drift = flow(vec2f(s.x / (40.0 * k), s.y / (60.0 * k) + t * 2.0)).x * 16.0 * k * min(f * 6.0, 1.0);
    let p = vec2f(s.x + drift + normalize(v + vec2f(0.01, 0.0)).x * min(f, 0.12) * 60.0 * k, y);
    // Up again, from the foot of the card to its head, in ropes.
    let rope = noise(vec2f(d.x / (13.0 * k), d.y / (90.0 * k) + 7.0));
    let o = over(t, 0.55 + (1.0 - d.y / e.size.y) * 0.16 + rope * 0.09 + jit.x * 0.02, 0.18);
    b.at = mix(p, d, back(soft(o), 0.5)) + vec2f(flow(d / (44.0 * k) + t).x * 30.0 * k * hill(o), 0.0);
    b.turn = smoothstep(0.45, 0.95, o);
    let gone = smoothstep(0.0, 0.16, f) * (1.0 - smoothstep(0.4, 1.0, o));
    b.dye = vec4f(mix(vec3f(0.16, 0.015, 0.025), vec3f(0.62, 0.06, 0.06), pow(jit.z, 3.0)), gone * 0.72);
    b.wide = 1.0;
    return b;
}

/// The picture catches, lifts off as embers and burns out on the way up; the next one rises into its place.
fn rise(s: vec2f, d: vec2f, t: f32, jit: vec4f, k: f32) -> Bit {
    var b: Bit;
    let edge = noise(s / (38.0 * k) + e.when.w) * 0.6 + noise(s / (11.0 * k)) * 0.25 + (1.0 - s.y / e.size.y) * 0.35;
    let f = max(t - 0.02 - edge * 0.36 - jit.x * 0.02, 0.0);
    let up = f * f * 1900.0 * k * (0.35 + 0.9 * jit.y) + f * 70.0 * k;
    let p = s + vec2f(flow(vec2f(s.x, s.y - up) / (54.0 * k)).x * 80.0 * k * min(f * 2.5, 1.0) + sin(t * 14.0 + jit.z * TAU) * 5.0 * k * min(f * 4.0, 1.0), -up);
    let o = over(t, 0.46 + (d.y / e.size.y) * 0.14 + noise(d / (30.0 * k) + 9.0) * 0.12 + jit.x * 0.02, 0.26);
    let c = back(1.0 - pow(1.0 - o, 3.0), 0.5);
    let q = d + vec2f(flow(d / (48.0 * k)).x * 50.0 * k * (1.0 - o) * hill(0.5 + o * 0.5), (1.0 - c) * (90.0 + 190.0 * jit.y) * k);
    let life = 0.12 + 0.34 * jit.w * jit.w;
    b.at = select(p, q, o > 0.0);
    b.turn = smoothstep(0.3, 0.9, o);
    let ember = mix(vec3f(0.95, 0.38, 0.07), vec3f(1.0, 0.84, 0.46), jit.z);
    let hot = select(smoothstep(0.0, 0.05, f) * (1.0 - 0.75 * smoothstep(life * 0.5, life, f)), (1.0 - smoothstep(0.1, 0.85, o)) * 0.9, o > 0.0);
    b.dye = vec4f(ember, hot);
    b.wide = select(1.0, 0.0, o <= 0.0 && f > life);
    return b;
}

/// Out of nothing: it rains, the rain swarms, and what is bright finds its place first, so the name is written before the wall behind it.
fn boot(d: vec2f, t: f32, jit: vec4f, k: f32, bright: f32) -> Bit {
    var b: Bit;
    let m = e.much.z;
    let c = floor(d / (5.0 * m));
    let lane = rnd(vec2f(c.x, 4.0), 5.0);
    let born = 0.16 * rnd(c, 6.0) + jit.x * 0.05;
    let f = max(t - born, 0.0);
    let rain = vec2f(d.x + (lane - 0.5) * 80.0 * k, (f * (500.0 + 700.0 * lane) - 10.0 - 40.0 * jit.w) * k);
    // The swarm: a ring of shoals about the middle.
    let a = rnd(c, 7.0) * TAU + (t - 0.2) * (2.6 + 2.2 * rnd(c, 8.0));
    let r = (0.16 + 0.34 * rnd(c, 9.0)) * e.size.y;
    let shoal = e.sink.zw + vec2f(cos(a) * r * 1.65, sin(a) * r * 0.8) + (d - (c * 5.0 + 2.0) * m) * 1.4 + flow(vec2f(a, r / 30.0)) * 34.0 * k + (jit.yz - 0.5) * 12.0 * k;
    let p = mix(rain, shoal, soft(over(t, born + 0.12, 0.26)));
    let o = over(t, 0.36 + (1.0 - bright) * 0.24 + noise(d / (28.0 * k)) * 0.08 + jit.x * 0.03, 0.26);
    b.at = mix(p, d, back(1.0 - pow(1.0 - o, 2.4), 0.8)) + flow(d / (50.0 * k) + t) * 26.0 * k * hill(o);
    b.turn = smoothstep(0.1, 0.7, o);
    b.dye = vec4f(ETHER * (0.12 + 0.8 * pow(rnd(c, 10.0), 3.0) + 0.3 * bright), (1.0 - smoothstep(0.35, 1.0, o)) * 0.95);
    b.wide = select(1.0, 0.0, f <= 0.0);
    return b;
}

/// A quick bend. Menus are drawn in towards what was chosen and let go; over the world a panel hangs from the picture like wet cloth.
/// `other`: how much this pixel has to change. What stays the same hardly moves.
fn bend(d: vec2f, t: f32, jit: vec4f, k: f32, other: f32, manner: f32) -> Bit {
    var b: Bit;
    let moved = 0.1 + 0.9 * smoothstep(0.015, 0.14, other);
    let v = e.sink.xy - d;
    var o: f32;
    if (manner < 1.5) {
        o = over(t, clamp(length(v) / (e.size.x * 0.6), 0.0, 1.0) * 0.3 + noise(d / (16.0 * k)) * 0.12, 0.58);
        let pull = hill(pow(o, 0.8)) * moved;
        let far = min(length(v) * (0.45 + 0.4 * jit.z), (34.0 + 80.0 * jit.w * jit.w) * k);
        b.at = d + turned(normalize(v + vec2f(0.01, 0.0)), 0.9 * (1.0 - o)) * far * pull + flow(d / (30.0 * k)) * 16.0 * k * pull;
    } else {
        // Sag (2) runs down the picture, its return (3) runs back up.
        let up = manner > 2.5;
        let fold = noise(vec2f(d.x / (22.0 * k), e.when.w));
        o = over(t, select(d.y, e.size.y - d.y, up) / e.size.y * 0.16 + fold * 0.2 + jit.x * 0.03, 0.6);
        let pull = hill(pow(o, 0.75)) * moved;
        b.at = d + vec2f(sign(d.x - e.sink.x) * 26.0 * k * fold, select(1.0, -1.0, up) * (16.0 + 74.0 * fold * fold + 14.0 * jit.w * jit.w) * k) * pull + flow(d / (36.0 * k)) * 12.0 * k * pull;
    }
    b.turn = smoothstep(0.42, 0.62, o);
    b.dye = vec4f(ETHER * 0.8, hill(o) * moved * select(0.05, 0.55, jit.y > 0.86));
    b.wide = 1.0;
    return b;
}

@vertex fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> Mid {
    let z = e.size.z;
    let n = vec2f(e.size.w, ceil(e.size.y / z));
    let home = vec2f(f32(i32(id) % i32(n.x)), f32(i32(id) / i32(n.x)));
    let manner = e.when.z;
    let k = e.size.y / 360.0;
    // Everything is timed on a line from 0 to 1.
    let t = e.when.x / e.when.y;
    // Pixels move in shreds of one to three, and each shred has its own luck.
    let c1 = floor(home / 3.0);
    let shred = select(floor(home / 2.0) + 400.0, c1, rnd(c1, 11.0) > 0.45);
    let own = select(shred, home + 900.0, rnd(shred, 12.0) > 0.72);
    let jit = vec4f(rnd(own, 13.0), rnd(own, 14.0), rnd(own, 15.0), rnd(own, 16.0));
    let s = source(home, n, e.much.y) * z; let d = home * z;
    let last = vec2i(e.size.xy) - 1;
    var b: Bit;
    if (manner < 0.5) { b.at = d; b.turn = soft(t); b.wide = 1.0; b.dye = vec4f(0.0); }
    else if (manner < 3.5) {
        let to = abs(textureLoad(new_, min(vec2i(d), last), 0).rgb - textureLoad(old_, min(vec2i(d), last), 0).rgb);
        // What must be read is home by a little past half way, so a quick hand can act at once: text and edges (sharp
        // steps of brightness), what was chosen, and, going back to play, the middle of the picture.
        let lit = dot(textureLoad(new_, min(vec2i(d), last), 0).rgb, vec3f(0.3, 0.55, 0.15));
        var edge = 0.0;
        for (var q = 0; q < 4; q++) {
            let side = vec2i(select(vec2(1, 0), vec2(0, 1), q > 1)) * select(1, -1, q % 2 == 1) * i32(z);
            edge = max(edge, abs(lit - dot(textureLoad(new_, clamp(vec2i(d) + side, vec2i(0), last), 0).rgb, vec3f(0.3, 0.55, 0.15))));
        }
        let near = select(1.0 - smoothstep(30.0, 90.0, length(d - e.sink.xy) / k), 1.0 - smoothstep(0.18, 0.3, length((d - e.size.xy * 0.5) / e.size.y)), manner > 2.5);
        let first = max(smoothstep(0.12, 0.3, edge), near);
        b = bend(d, min(t / mix(1.0, 0.55, first), 1.0), jit, k, max(to.r, max(to.g, to.b)), manner);
    }
    else if (manner < 5.5) { b = hole(s, d, t, jit, k, manner > 4.5); }
    else if (manner < 6.5) { b = bleed(s, d, t, jit, k); }
    else if (manner < 7.5) { b = rise(s, d, t, jit, k); }
    else { let c = textureLoad(new_, min(vec2i(d), last), 0).rgb; b = boot(d, t, jit, k, smoothstep(0.12, 0.6, max(c.r, max(c.g, c.b)))); }
    let q = vec2f(f32(i & 1u), f32(i >> 1u)) * z * b.wide;
    let at = (floor(b.at + 0.5) + q) / e.size.xy;
    var o: Mid;
    o.clip = vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    o.local = q; o.from_ = s; o.to = d; o.dye = b.dye; o.turn = b.turn;
    return o;
}
@fragment fn fs(m: Mid) -> @location(0) vec4f {
    let last = vec2i(e.size.xy) - 1;
    let l = floor(m.local);
    let a = textureLoad(old_, min(vec2i(m.from_ + l), last), 0).rgb;
    let b = textureLoad(new_, min(vec2i(m.to + l), last), 0).rgb;
    // A pixel keeps its own light and shade while it takes the colour of where it has been.
    let c = mix(a, b, m.turn);
    return vec4f(mix(c, m.dye.rgb * (0.7 + 0.6 * max(c.r, max(c.g, c.b))), m.dye.a), 1.0);
}

// What shows between the pixels while they are away: the ether, dark, and never quite still.
@vertex fn deep(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
@fragment fn dark(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = floor(at.xy);
    let t = e.when.x;
    let p = px / (70.0 * e.size.y / 360.0);
    let bent = vec2f(noise(p + vec2f(t * 0.5, 1.7)), noise(p + vec2f(5.2, -t * 0.4))) * 2.6;
    let v = noise(p * 1.4 + bent);
    let vein = pow(clamp(1.0 - abs(v - 0.5) * 5.0, 0.0, 1.0), 2.0);
    let shade = floor((v * 0.55 + vein * 0.75) * 5.0 + bayer(vec2i(px / e.much.z))) / 5.0;
    let c = vec3f(0.012, 0.020, 0.030) + vec3f(0.020, 0.062, 0.066) * shade;
    let now = mix(textureLoad(old_, vec2i(px), 0).rgb, textureLoad(new_, vec2i(px), 0).rgb, smoothstep(0.3, 0.7, t / e.when.y));
    return vec4f(mix(now * 0.62 + c * 0.6, c, e.much.x), 1.0);
}
