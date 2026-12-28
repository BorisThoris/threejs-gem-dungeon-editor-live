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
/// How thick the others are at a point: steam, spores, poison fumes, foul air. Each keeps to its own height and reaches further
/// up and down from there the more of it there is, as the rules have it (`smoke::at`).
struct Hangs { much: vec4f, dust: f32 }
fn gas_at(p: vec3f) -> Hangs {
    let c = p.xy - 0.5; let i = vec2i(floor(c)); let f = c - floor(c);
    var much = vec4f(0.0); var dust = 0.0; var all = 0.0;
    for (var k = 0; k < 4; k++) {
        let t = i + vec2i(k & 1, k >> 1u);
        if (t.x < 0 || t.y < 0 || t.x >= MAP || t.y >= MAP || tile_at(t).r > 0.5) { continue; }
        let near = select(1.0 - f.x, f.x, (k & 1) == 1) * select(1.0 - f.y, f.y, k > 1);
        var v = textureLoad(ground, t + vec2i(0, GAS), 0);
        // The last is dust where it is odd, and foul air where it is even.
        if ((i32(v.a * 255.0 + 0.5) & 1) == 1) { dust += v.a * v.a * near; v.a = 0.0; }
        much += v * v * near; all += near;
    }
    much /= max(all, 0.05);
    dust /= max(all, 0.05);
    let high = (p.z - foot(vec2i(floor(p.xy)))) / GAS_ROOM;
    return Hangs(much * clamp((vec4f(GAS_DEEP.x) + GAS_DEEP.y * much - abs(vec4f(high) - GAS_RISES)) / GAS_EDGE, vec4f(0.0), vec4f(1.0)),
        dust * clamp((GAS_DEEP.x + GAS_DEEP.y * dust - abs(high - GAS_RISES.w)) / GAS_EDGE, 0.0, 1.0));
}

/// What there is at a point: how much it takes on a tile's length, and its colour.
struct Air { rgb: vec3f, thick: f32 }
/// So much more in it: `rgb` is its colour, as often as there is of it. Nothing with nothing added is nothing, and has a colour too.
fn mixed(a: Air, rgb: vec3f, thick: f32) -> Air { let all = a.thick + thick; return Air((a.rgb * a.thick + rgb) / max(all, 0.00001), all); }
fn air_at(p: vec3f, clean: f32) -> Air {
    var a = Air(vec3f(0.62, 0.68, 0.8), clean);
    if (g.air.x > 0.0) {
        // In rolls as coarse as everything else, that drift.
        let s = 0.75 * g.air.x * smoke_at(p) * (0.35 + 1.3 * noise(p.xy * 1.3 + vec2f(p.z * 2.0 - g.air.y * 0.16, g.air.y * 0.11)));
        a = mixed(a, vec3f(0.26, 0.23, 0.21) * s, s);
    }
    if (g.gas.x > 0.5) {
        let hangs = gas_at(p);
        let much = hangs.much;
        if (dot(much, vec4f(1.0)) + hangs.dust > 0.004) {
            // Each has a grain of its own, so that nobody needs its colour: steam comes in rolls, fumes in threads that stand, foul air in
            // thin beds that lie on each other, dust in rolls as steam does. Spores are even, and the specks in them tell of them. A grain is 1 in the middle of
            // all it can be, so that as much is hidden as the guards go by.
            let t = g.air.y;
            let roll = noise(p.xy * 1.7 + vec2f(p.z * 1.1 - t * 0.35, t * 0.2 - p.z * 1.6));
            let fine = noise(p.xy * 5.0 + vec2f(sin(p.z * 3.0 + t * 0.6), cos(p.z * 2.3 - t * 0.5)) * 0.35);
            let bed = sin(p.z * 26.0 + roll * 9.0 + t * 0.9);
            let each = g.air.x * much * GAS_TAKES * vec4f(1.82 * smoothstep(0.2, 0.75, roll * 0.7 + fine * 0.3), 1.0, 3.65 * smoothstep(0.5, 0.8, fine), 1.79 * smoothstep(-0.3, 0.9, bed) + 0.29);
            let dust = g.air.x * hangs.dust * GAS_DUST * 1.82 * smoothstep(0.2, 0.75, roll * 0.7 + fine * 0.3);
            let all = dot(each, vec4f(1.0)) + dust;
            a = mixed(a, dust * vec3f(0.59, 0.56, 0.52) + each.x * vec3f(0.8, 0.87, 0.92) + each.y * vec3f(0.85, 0.5, 0.22) + each.z * vec3f(0.5, 0.15, 0.85) + each.w * vec3f(0.52, 0.62, 0.14), all);
        }
    }
    if (g.fall.z > 0.0) {
        let m = mist_at(p.z, foot(vec2i(floor(p.xy)))) * (0.25 + 1.5 * noise(p.xy * 0.22 - g.wind.xy * 0.02 * g.wind.w));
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
    let d2 = dot(m.at.xyz - p, m.at.xyz - p);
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

// Specks: whatever hangs in the air, a piece at a time. They have no store: each is where the drift has taken it in a box about the
// eye, is there only if the air is thick enough for it, and shines by the light the air has there.
const BOX: vec3f = vec3f(9.0, 9.0, 3.2);
struct Speck { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) p: vec3f, @location(1) @interpolate(flat, either) z: f32, @location(2) @interpolate(flat, either) one: f32 }
@vertex fn vs_speck(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> Speck {
    let id = vec2f(f32(n), f32(n / 97u));
    let seed = vec3f(hash(id), hash(id + 31.7), hash(id + 77.3));
    let t = select(g.eye.w, 0.0, g.wet.z > 0.5);
    let drift = vec3f(0.05 * sin(t * 0.31 + seed.y * 40.0), 0.05 * cos(t * 0.27 + seed.x * 40.0), 0.03 * sin(t * 0.4 + seed.z * 40.0)) + vec3f(g.wind.xy * 0.3 * t, -0.02 * t);
    let p = g.eye.xyz + (fract(seed + (drift - g.eye.xyz) / BOX) - 0.5) * BOX;
    var o: Speck;
    let at = place(p);
    let mid = vec2f(at.x, -at.y) / max(at.w, 0.01);
    // As small as can be, on the picture's own grid.
    let px = (floor((mid * 0.5 + 0.5) * g.size.xy) + corner(i) * speck_wide()) / g.size.xy * 2.0 - 1.0;
    o.clip = select(vec4f(2.0, 2.0, 0.0, 1.0), vec4f(px.x, -px.y, PAST_HANDS, 1.0), at.w > 0.3);
    o.p = p; o.z = at.w; o.one = fract(seed.x * 57.0 + seed.y * 13.0);
    return o;
}
@fragment fn speck(m: Speck) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let far = far_of(textureLoad(t1, px, 0));
    if (far > 0.0 && m.z > far) { discard; }
    // A few, and only where there is light in the air for them.
    let c = sound(textureLoad(t0, min(px / coarse(), vec2i(textureDimensions(t0)) - 1), 0)).rgb;
    let lit = smoothstep(0.03, 0.3, luma(c) * g.out_.y);
    if (m.one > 0.09 * lit * min(air_at(m.p, CLEAN).thick * 4.0, 1.0)) { discard; }
    let own = 0.5 + 1.1 * hash(vec2f(m.one, 3.1));
    return vec4f(c * own, 0.0);
}
