// Light seen in the air. What the air of a tile takes from light (`takes_in`) is what one sees there: there is no other rule for a
// halo, a shaft or a beam. First into a picture of its own, half as large as the game's own pixels make it: a veil (what the air hides, and the little
// it shows without a lamp), then lamp by lamp. Then laid over the finished scene, with specks where thick air is lit.
// t0: the air, when it is laid; t1: shape
struct In { @location(0) at: vec4f, @location(1) color: vec4f, @location(2) box: vec4f, @location(3) ends: f32 } // as in light.wgsl
struct Mid { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) at: vec4f, @location(1) @interpolate(flat, either) color: vec4f, @location(2) @interpolate(flat, either) ends: f32 }

/// Pixels of the scene to one of the air's, each way.
fn coarse() -> i32 { return i32(g.gas.z); }
/// By so much light from the sky a lamp in the air begins to be lost in the day, and is.
const DAY: vec2f = vec2f(0.1, 0.28);
/// On the coarsest step (quality.rs) four neighbours look at four depths, not sixteen at sixteen, and lamps far off are not seen in the
/// air. What hides is the same on every step.
fn cheap() -> bool { return g.gas.w > 0.5; }
/// Which of its depths a pixel looks at, 0 to 1.
fn turn(p: vec2i) -> f32 { if (cheap()) { return (f32((p.x & 1) * 2 + ((p.x ^ p.y) & 1)) + 0.5) / 4.0; } return bayer(p); }
/// Even the cleanest air shows something close to a flame.
const CLEAN: f32 = 0.006;

// The rows and `tuning::gas` own these; a test in haze.rs holds them to it.
const GAS_RISES: vec4f = vec4f(0.7, 0.4, 0.4, 0.0);
const GAS_DEEP: vec2f = vec2f(0.22, 0.75);
const GAS_EDGE: f32 = 0.25;
const GAS: i32 = 897; // the row of the ground's picture where they begin, `GAS` in gpu.rs
const GAS_ROOM: f32 = 2.6;
/// What a tileful of each takes on a tile's length: `TAKES` in lightway.rs times what its row hides.
const GAS_TAKES: vec4f = vec4f(0.9375, 0.28125, 0.375, 0.28125);
const GAS_DUST: f32 = 0.84375;
/// How fast each goes to where there is less of it: `spreads` in its row. What is slow to mix keeps its edge, in still air too.
const GAS_SPREADS: vec4f = vec4f(2.4, 0.8, 1.0, 0.5);
const DUST_SPREADS: f32 = 1.2;
const SMOKE_SPREADS: f32 = 1.6;
/// What spreads slower than this has a sharper edge than `GAS_EDGE`, by as much as it is slower.
const MIXES: f32 = 1.5;
/// How much of each is loose grains, which are seen one by one. The rest is vapour, which is not: `grainy` in haze.rs asks the bank.
const GAS_GRAINS: vec4f = vec4f(0.0, 1.0, 0.0, 0.0);
const DUST_GRAINS: f32 = 1.0;
const SMOKE_GRAINS: f32 = 1.0;
/// How much sharper an edge is where the air of one tile runs into the next, for all the difference there can be between the two.
const RUNS: f32 = 3.0;
/// Between the middles of two tiles: how much of the second there is, and how steeply that changes. What hangs over a tile keeps
/// together about its middle and gives way to the next between them, so a cloud is as lumpy as its tiles are unlike, and even air is even.
fn lumps(f: vec2f) -> vec4f { return vec4f(f * f * (3.0 - 2.0 * f), 6.0 * f * (1.0 - f)); }
/// `smoke_at` with the lumps and the edge of what is on its way: as much of it, and as low.
fn smoke_in(p: vec3f) -> f32 {
    let c = p.xy - 0.5; let i = vec2i(floor(c)); let l = lumps(c - floor(c));
    let red = vec4f(tile_at(i).r, tile_at(i + vec2i(1, 0)).r, tile_at(i + vec2i(0, 1)).r, tile_at(i + vec2i(1, 1)).r);
    let open = step(red, vec4f(0.5));
    let near = open * vec4f((1.0 - l.x) * (1.0 - l.y), l.x * (1.0 - l.y), (1.0 - l.x) * l.y, l.x * l.y);
    let much = dot(near, red) * 2.2 / max(dot(near, vec4f(1.0)), 0.05);
    if (much <= 0.0) { return 0.0; }
    // Nothing runs into a wall: it counts as having what there is here.
    let has = mix(vec4f(much), red * 2.2, open);
    let runs = length(vec2f(mix(has.y - has.x, has.w - has.z, l.y), mix(has.z - has.x, has.w - has.y, l.x)) * l.zw);
    let under = lid(vec2i(floor(p.xy))) - p.z;
    let half_ = (0.225 + 0.5 * much) / max(1.0 + RUNS * runs / SMOKE_SPREADS, 1.0); let mid = 0.475 + 1.4 * much;
    return much * much * (1.0 - smoothstep(mid - half_, mid + half_, under));
}
/// How thick the others are at a point: steam, spores, poison fumes, foul air. Each keeps to its own height and reaches further
/// up and down from there the more of it there is, as the rules have it (`smoke::at`).
/// Dust hangs with the foul air, at its height, and `dust` is its share of that.
struct Hangs { much: vec4f, dust: f32 }
fn gas_at(p: vec3f) -> Hangs {
    let c = p.xy - 0.5; let i = vec2i(floor(c)); let l = lumps(c - floor(c));
    var much = vec4f(0.0); var dust = 0.0; var all = 0.0;
    var east = vec4f(0.0); var south = vec4f(0.0); var ways = vec2f(0.0);
    for (var k = 0; k < 4; k++) {
        let to = vec2i(k & 1, k >> 1u); let t = i + to;
        if (any(t != clamp(t, vec2i(0), vec2i(MAP - 1))) || tile_at(t).r > 0.5) { continue; }
        let side = select(1.0 - l.xy, l.xy, to == vec2i(1)); let near = side.x * side.y;
        let v = textureLoad(ground, t + vec2i(0, GAS), 0); let has = v * v; let part = has * near;
        // The last is dust where it is odd, and foul air where it is even.
        dust += part.w * f32(i32(v.a * 255.0 + 0.5) & 1);
        much += part; all += near;
        let on = vec2f(to * 2 - 1) * side.yx;
        east += has * on.x; south += has * on.y; ways += on;
    }
    dust /= max(much.w, 1e-5);
    much /= max(all, 0.05);
    // Nothing runs into a wall: it counts as having what there is here.
    east = (east - much * ways.x) * l.z; south = (south - much * ways.y) * l.w;
    let spreads = vec4f(GAS_SPREADS.xyz, mix(GAS_SPREADS.w, DUST_SPREADS, dust));
    let edge = max(MIXES / max(spreads, vec4f(0.1)), vec4f(1.0)) + RUNS * sqrt(east * east + south * south) / max(spreads, vec4f(0.1));
    let high = (p.z - foot(vec2i(floor(p.xy)))) / GAS_ROOM;
    let within = (vec4f(GAS_DEEP.x) + GAS_DEEP.y * much - abs(vec4f(high) - GAS_RISES)) / GAS_EDGE;
    return Hangs(much * clamp((within - 0.5) * edge + 0.5, vec4f(0.0), vec4f(1.0)), dust);
}

/// What there is at a point: how much it takes on a tile's length, its colour, and how many tilefuls of it are grains.
struct Air { rgb: vec3f, thick: f32, grains: f32 }
/// So much more in it: `rgb` is its colour, as often as there is of it. Nothing with nothing added is nothing, and has a colour too.
fn mixed(a: Air, rgb: vec3f, thick: f32) -> Air { let all = a.thick + thick; return Air((a.rgb * a.thick + rgb) / max(all, 0.00001), all, a.grains); }
fn air_at(p: vec3f, clean: f32) -> Air {
    var a = Air(vec3f(0.62, 0.68, 0.8), clean, 0.0);
    if (g.air.x > 0.0) {
        let much = g.air.x * smoke_in(p); let s = 0.75 * much;
        a = mixed(a, vec3f(0.26, 0.23, 0.21) * s, s);
        a.grains += much * SMOKE_GRAINS;
    }
    if (g.gas.x > 0.5) {
        let hangs = gas_at(p);
        let much = hangs.much;
        if (dot(much, vec4f(1.0)) > 0.004) {
            let each = g.air.x * much * vec4f(GAS_TAKES.xyz, mix(GAS_TAKES.w, GAS_DUST, hangs.dust));
            let all = dot(each, vec4f(1.0));
            a = mixed(a, each.x * vec3f(0.8, 0.87, 0.92) + each.y * vec3f(0.85, 0.5, 0.22) + each.z * vec3f(0.5, 0.15, 0.85) + each.w * mix(vec3f(0.52, 0.62, 0.14), vec3f(0.59, 0.56, 0.52), hangs.dust), all);
            a.grains += g.air.x * dot(much, vec4f(GAS_GRAINS.xyz, mix(GAS_GRAINS.w, DUST_GRAINS, hangs.dust)));
        }
    }
    if (g.fall.z > 0.0) {
        // The gust that lays the grass over thins it, and in the lull behind it gathers.
        let m = mist_at(p.z, foot(vec2i(floor(p.xy)))) * (1.0 + (0.75 - length(blows_at(p.xy)) / max(g.wind.z, 0.01)) * min(g.wind.z, 1.0));
        a = mixed(a, vec3f(0.8, 0.86, 0.95) * m, m);
    }
    return a;
}
/// How far it is along a way that rises so much to a hole that high. Nothing where the way does not lead there.
fn to_hole(high: f32, rises: f32) -> f32 { return max((high - g.eye.z) / select(rises, 0.0001, abs(rises) < 0.0001), 0.0); }
/// Where the air of this place begins: at the eye, or at the hole one looks through. What is before that belongs to the other picture.
fn begins(rises: f32) -> f32 { if (g.gate.y == 0.0) { return 0.0; } return to_hole(g.gate.x, rises); }
/// The way through a pixel of the scene, one long, and how far it goes until something stands there, or until it is in another place.
fn sees(px: vec2i) -> vec4f {
    let to = ray(vec2f(px) + 0.5);
    let far = far_of(textureLoad(t1, px, 0));
    let long = length(to);
    var end = select(far, g.fwd.w, far <= 0.0) * long;
    if (g.gate.w > 0.0 && far <= 0.0) { let hole = to_hole(g.gate.z, to.z / long); if (hole > 0.0) { end = min(end, hole); } }
    return vec4f(to / long, end);
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
/// Behind all that is in the player's hands, which lies in the first two hundredths (grain.wgsl), and before the rest.
const PAST_HANDS: f32 = 0.0205;
@vertex fn vs_lay(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(full(i).xy, PAST_HANDS, 1.0); }

/// What the air hides on the way out from the eye, in a, which clean air does not; and what it shows by the light that is everywhere.
@fragment fn veil(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let half_ = vec2i(at.xy);
    let see = sees(half_ * coarse() + coarse() / 2);
    let from_ = begins(see.z);
    let end = max(min(see.w, select(16.0, 42.0, g.fall.z > 0.0)) - from_, 0.0);
    var sum = 0.0; var hue = vec3f(0.0);
    for (var k = 0; k < 6; k++) {
        let s = from_ + end * (f32(k) + turn(half_)) / 6.0;
        let a = air_at(g.eye.xyz + see.xyz * s, 0.0);
        let thick = a.thick * parted(s);
        sum += thick; hue += a.rgb * thick;
    }
    let gone = 1.0 - exp(-sum * end / 6.0);
    // Below there is no such light but the eye's own least, and little of that: what the air shows of itself lies over all that stands
    // in it.
    let light = vec3f(LEAST * 0.2) + mix(g.horizon.rgb, g.fill.rgb, 0.5) * g.sun.w;
    return vec4f(hue / max(sum, 0.00001) * light * gone / g.out_.y, gone);
}

@vertex fn vs_lamp(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    o.clip = vec4f(mix(v.box.xy, v.box.zw, corner(i)), 0.0, 1.0);
    o.at = v.at; o.color = v.color; o.ends = v.ends;
    if (cheap() && distance(v.at.xyz, g.eye.xyz) > FAR_LAMP) { o.clip = vec4f(2.0, 2.0, 0.0, 1.0); }
    return o;
}
/// Further off than this the coarsest step sees none; before that they grow faint.
const FAR_LAMP: f32 = 24.0;
/// One lamp. Each pixel looks at one point of its way out, sooner one near the lamp, and asks what light gets there; sixteen
/// neighbours look at sixteen, and `lay` evens them out.
@fragment fn lamp(m: Mid) -> @location(0) vec4f {
    let half_ = vec2i(m.clip.xy);
    let see = sees(half_ * coarse() + coarse() / 2);
    let to = m.at.xyz - g.eye.xyz;
    let near = dot(to, see.xyz);
    let off2 = max(dot(to, to) - near * near, 0.0);
    let r2 = m.at.w * m.at.w; let end2 = min(r2, m.ends * m.ends);
    if (off2 >= end2) { discard; }
    let half_way = sqrt(end2 - off2);
    let from_ = max(near - half_way, max(begins(see.z), 0.05)); let until = min(near + half_way, see.w);
    if (until <= from_) { discard; }
    // As wide as the flame itself, no light comes nearer to a point.
    let off = sqrt(off2 + 0.02);
    let a0 = atan((from_ - near) / off); let a1 = atan((until - near) / off);
    let s = near + off * tan(mix(a0, a1, turn(half_)));
    let p = g.eye.xyz + see.xyz * s;
    let on = m.at.xyz - p; let d2 = dot(on, on);
    let k = min(d2 / r2, 1.0);
    let air = air_at(p, CLEAN);
    let got = passes(p, m.at.xyz, most_of(m.color.a));
    if (got.x <= 0.0) { discard; }
    // Ends at nothing where the lamp's light does: there is no edge.
    let fades = (1.0 - k) * (1.0 - k) / (1.0 + 2.5 * k) * running_out(sqrt(d2), m.ends);
    // The lamp in the hand throws its light ahead.
    let thrown = select(1.0, 0.35 + 0.9 * g.hand_color[0].a * smoothstep(0.3, 1.0, dot(see.xyz, g.fwd.xyz)), m.color.a < 0.0);
    // Vapour lets red by sooner than blue: so a flame is redder the more of it lies between.
    let hand = m.color.a < 0.0;
    var back = exp(-(got.y * select(1.0, parted_to(sqrt(d2)), hand) + air.thick * s * parted_to(s) * 0.5) * vec3f(0.85, 1.03, 1.28));
    // By day an eye sees little of a lamp: compose.wgsl.
    if (g.sun.w > 0.5) { back *= 1.0 - smoothstep(DAY.x, DAY.y, luma(g.fill.rgb) + luma(g.sunlight.rgb) * 0.5); }
    if (cheap()) { back *= 1.0 - smoothstep(FAR_LAMP - 6.0, FAR_LAMP, distance(m.at.xyz, g.eye.xyz)); }
    let much = air.thick * (a1 - a0) / off * fades * thrown * got.x * 0.45 * parted(s);
    return vec4f(m.color.rgb * back * air.rgb * much / g.out_.y, 0.0);
}

/// Whether a pixel of the small picture looks about as far as that.
fn alike(q: vec2i, own: f32) -> bool {
    let f = far_of(textureLoad(t1, clamp(q, vec2i(0), vec2i(textureDimensions(t0)) - 1) * coarse() + coarse() / 2, 0));
    return abs(select(f, g.fwd.w, f <= 0.0) - own) < 0.3 + own * 0.12;
}
/// Over the scene, one pixel to a pixel: what the sixteen next to it saw that look as far as it does, in steps.
@fragment fn lay(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let most = vec2i(textureDimensions(t0)) - 1;
    let far = far_of(textureLoad(t1, px, 0));
    let own = select(far, g.fwd.w, far <= 0.0);
    // Any four by four next to each other look at all sixteen depths. By an edge the four slide over to this pixel's own side, or
    // some depths would be missing there and a dark line stand beside every pillar.
    let wide = select(4, 2, cheap());
    var first = (px - coarse() / 2) / coarse() - select(1, 0, cheap());
    if (!cheap()) {
        let side = vec4<bool>(alike(first + vec2i(0, 1), own), alike(first + vec2i(3, 1), own), alike(first + vec2i(1, 0), own), alike(first + vec2i(1, 3), own));
        if (side.x != side.y) { first.x += select(2, -2, side.x); }
        if (side.z != side.w) { first.y += select(2, -2, side.z); }
    }
    var sum = vec4f(0.0); var all = 0.0;
    for (var k = 0; k < wide * wide; k++) {
        let q = clamp(first + vec2i(k % wide, k / wide), vec2i(0), most);
        let f = far_of(textureLoad(t1, q * coarse() + coarse() / 2, 0));
        let there = select(f, g.fwd.w, f <= 0.0);
        let w = 0.002 + exp(-abs(there - own) / (0.08 + own * 0.06));
        sum += sound(textureLoad(t0, q, 0)) * w; all += w;
    }
    var c = sum / all;
    c.a = min(c.a, 1.0);
    // Nor does light in the air drown what stands behind it, however bright the lamp.
    let up_to = 0.3;
    let full_ = max(c.r, max(c.g, c.b)) * g.out_.y;
    c = vec4f(c.rgb * up_to / (up_to + full_), c.a);
    let m = full_ * up_to / (up_to + full_);
    if (m > 0.00005) {
        // Steps as on the screen: even to the eye, so finer where it is dark.
        let v = pow(m, 0.45) * 26.0;
        let q = floor(v + bayer(px)) / 26.0;
        c = vec4f(c.rgb * pow(q, 2.2222) / m, c.a);
    }
    // Asked here and not in the small picture, so that it goes by how far this very pixel looks.
    return vec4f(c.rgb, min(floor(c.a * 24.0 + bayer(px)) / 24.0, most_hid(own)));
}

// Specks: what hangs in the air as grains, a piece at a time. Each tile of the air has places for a few, and as many of them are taken as
// there are grains in the air there; clean air and vapour have none. They shine by the light that falls there. Which way they go is what
// moves them: the wind, and whoever stands among them.
/// From the floor one stands on to the ceiling, and most of them where one looks: so many tiles ahead is their middle.
const ABOUT: vec3i = vec3i(9, 9, 3);
const AHEAD: f32 = 3.5;
/// Places in a tile. `SPECKS` in air.rs is all of them.
const PLACES: i32 = 12;
/// How much brighter a grain is than all the air behind it, where that takes everything on a tile's length.
const SHOWN: f32 = 2.0;
/// How wide a piece is: a third of the grain that all bodies here are made of. And how high an eye is carried: `EYE_H` in tuning.rs.
const PIECE: f32 = 0.0138889;
const EYE: f32 = 1.35;
/// How far the gusts of `g.wind.w` have come for each tile of the way: `GUSTS` in tuning.rs.
const GUSTS: f32 = 0.35;
struct Speck { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) p: vec3f, @location(1) @interpolate(flat, either) z: f32, @location(2) @interpolate(flat, either) least: f32 }
@vertex fn vs_speck(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> Speck {
    // How far the wind has come, in tiles. It takes all of them along.
    let gone = vec3f(g.wind.xy / max(g.wind.z, 0.01) * g.wind.w / GUSTS, 0.0);
    let k = i32(n); let one = k / (ABOUT.x * ABOUT.y * ABOUT.z);
    let tile = vec3f(vec3i(floor(g.eye.xyz - gone + vec3f(g.fwd.xy * AHEAD, -EYE))) - vec3i(ABOUT.xy / 2, 0) + vec3i(k % ABOUT.x, k / ABOUT.x % ABOUT.y, k / (ABOUT.x * ABOUT.y) % ABOUT.z));
    // Where in its tile a piece hangs nobody keeps: this is dice, thrown once for each place.
    let id = tile.xy + vec2f(tile.z * 17.0, f32(one) * 31.0);
    var p = tile + vec3f(hash(id), hash(id + 31.7), hash(id + 77.3)) + gone;
    for (var m = 0; m < 8; m++) {
        // Where a body is there is no air: it has made way, and lies closer about them.
        let body = g.movers[m]; let off = p.xy - body.xy; let far = max(length(off), 0.01);
        if (body.z > 0.0 && far < 2.0 * body.z) { p = vec3f(body.xy + off / far * (body.z + 0.5 * far), p.z); }
    }
    var o: Speck;
    let at = place(p);
    let mid = vec2f(at.x, -at.y) / max(at.w, 0.01);
    // On the picture's own grid, never less than can be seen, and close to the eye no more than a few times that.
    let wide = clamp(floor(PIECE * g.size.x / (2.0 * g.right.w * max(at.w, 0.3)) + 0.5), speck_wide(), 5.0 * speck_wide());
    let px = (floor((mid * 0.5 + 0.5) * g.size.xy) + corner(i) * wide) / g.size.xy * 2.0 - 1.0;
    o.clip = select(vec4f(2.0, 2.0, 0.0, 1.0), vec4f(px.x, -px.y, PAST_HANDS, 1.0), at.w > 0.3);
    o.p = p; o.z = at.w; o.least = (f32(one) + 0.5) / f32(PLACES);
    return o;
}
@fragment fn speck(m: Speck) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let far = far_of(textureLoad(t1, px, 0));
    if (far > 0.0 && m.z > far) { discard; }
    let air = air_at(m.p, 0.0);
    if (m.least > air.grains) { discard; }
    // The light where it hangs, the same for all of it: four neighbours there, for each has looked at a depth of its own.
    let at = place(m.p); let mid = (vec2f(at.x, -at.y) / max(at.w, 0.01) * 0.5 + 0.5) * g.size.xy;
    let first = vec2i(mid) / coarse(); let most = vec2i(textureDimensions(t0)) - 1;
    var c = vec3f(0.0);
    for (var k = 0; k < 4; k++) { c += sound(textureLoad(t0, clamp(first + vec2i(k & 1, k >> 1u), vec2i(0), most), 0)).rgb * 0.25; }
    // What the air shows there is the light in it times how much it takes: a grain shows the light, however thin the rest is.
    return vec4f(c * SHOWN / max(air.thick, 0.05), 0.0);
}
