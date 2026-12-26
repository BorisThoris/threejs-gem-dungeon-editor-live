// Running water. Three kinds of piece: 0 the top of it on one tile, 1 one tile's width of it falling, 2 rock it has wetted.
struct In {
    @location(0) at: vec4f,   // x, y, kind; of a fall: which layer; of a top: the colour of what is adrift, as one number
    @location(1) z: vec4f,    // 0: height at the corners, north-west first. 1: lip, foot, how far out it lands, half its width. 2: top, bottom, and the fall's
    @location(2) drop: vec4f, // 0: nothing. 1, 2: which way it faces; seconds it falls, or how far to the side; 1: how much of it comes down
    @location(3) flow_a: vec4f, @location(4) flow_b: vec4f, // which way it runs at the corners, in quarters of 16 tiles a second
    @location(5) foam: vec4f, // how white it is there. 1: how much of it is ice at its one side, in the middle, at the other
    @location(6) meta_: vec4u, // 0: which neighbours are dry; depth * 200; bit 0: in a pool, the next four: which corners have slipped; 1 if anything is adrift there. 1: bit 0 and 1, goes on to that side. 1, 2: bit 2 and 3, that end has slipped
    @location(7) slick: vec4f, // how thick what is adrift lies at the corners
    @location(8) lid: u32,    // which of its 16 cells have something on them that stands; its colour is then that of the tile
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) uv: vec2f,
    @location(2) @interpolate(flat, either) kind: vec4f, @location(3) @interpolate(flat, either) z: vec4f, @location(4) @interpolate(flat, either) drop: vec4f,
    @location(5) @interpolate(flat, either) flow_a: vec4f, @location(6) @interpolate(flat, either) flow_b: vec4f, @location(7) @interpolate(flat, either) foam: vec4f, @location(8) @interpolate(flat, either) meta_: vec4u, @location(9) @interpolate(flat, either) slick: vec4f,
    @location(10) @interpolate(flat, either) lid: u32,
    @location(11) swell: vec4f, // how steep it is each way, how much of it is foam, how high it stands; foam below 0: this does not move
}
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }
const FAST: f32 = 4.0;
const BENDS: f32 = 10.0;
const FINE: f32 = 24.0; // grains to a tile, as on the floor

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    let c = corner(i % 6u);
    var at = vec3f(0.0); o.uv = c;
    if (v.at.z < 0.5) {
        let k = u32(c.x) + 2u * u32(c.y);
        at = vec3f(v.at.xy + c, v.z[k]);
        if ((v.meta_.z & (2u << k)) != 0u) { at += vec3f(slipped(at.xy), 0.0); }
    }
    else {
        let side = vec2f(v.drop.y, -v.drop.x);
        if (v.at.z < 1.5) {
            // It leaves at a walk and comes down like anything that falls: strips of equal time.
            let t = (f32(i / 6u) + c.y) / BENDS;
            // Ice stands out from it, here more and there less, and the hanging part of it farthest.
            let iced = mix(v.foam.x, v.foam.z, c.x);
            let lumps = iced * t * (0.7 * (1.0 - t * t) + 0.35 * v.at.w);
            let more = 1.0 + 0.16 * v.at.w;
            at = vec3f(v.at.xy + side * (c.x * 2.0 - 1.0) * v.z.w + v.drop.xy * (v.z.z * t * more + lumps), mix(v.z.x, v.z.y - 0.02, t * t));
            o.uv = vec2f(c.x, t);
        } else { at = vec3f(v.at.xy + side * (c.x - 0.5), mix(v.z.x, v.z.y, c.y)); }
        // The edge of the rock is not straight, and what goes over it neither.
        if ((v.meta_.x & select(4u, 8u, c.x > 0.5)) != 0u) { at += vec3f(slipped(round(v.at.xy + side * (c.x - 0.5))), 0.0); }
    }
    o.swell = vec4f(0.0, 0.0, -1.0, 0.0);
    o.clip = place(at); o.at = at; o.kind = v.at; o.z = v.z; o.drop = v.drop; o.flow_a = v.flow_a; o.flow_b = v.flow_b; o.foam = v.foam; o.meta_ = v.meta_; o.slick = v.slick; o.lid = v.lid;
    return o;
}

/// The top of a tile where something disturbs it, cell by cell: see `Heave`.
struct Heave { @location(9) a: vec4u, @location(10) b: vec4u, @location(11) c: vec4u, @location(12) d: vec4u, @location(13) e: vec4u, @location(14) f: vec4u, @location(15) last: u32 }
@vertex fn vs_heaves(@builtin(vertex_index) i: u32, v: In, m: Heave) -> Mid {
    var o: Mid;
    let c = vec2u(corner(i % 6u)) + vec2u(i / 6u % 4u, i / 24u);
    let k = c.x + c.y * 5u;
    var all = array<vec4u, 7>(m.a, m.b, m.c, m.d, m.e, m.f, vec4u(m.last, 0u, 0u, 0u));
    let one = all[k / 4u][k % 4u];
    let up = (f32(one & 255u) - 128.0) / 127.0 * 0.32;
    let u = vec2f(c) / 4.0;
    var at = vec3f(v.at.xy + u, mix(mix(v.z.x, v.z.y, u.x), mix(v.z.z, v.z.w, u.x), u.y) + up);
    o.swell = vec4f((vec2f(f32((one >> 16u) & 255u), f32(one >> 24u)) - 128.0) / 127.0 * 1.2, f32((one >> 8u) & 255u) / 255.0, up);
    o.clip = place(at); o.at = at; o.uv = u; o.kind = v.at; o.z = v.z; o.drop = v.drop; o.flow_a = v.flow_a; o.flow_b = v.flow_b; o.foam = v.foam; o.meta_ = v.meta_; o.slick = v.slick; o.lid = v.lid;
    return o;
}

/// Whether something stands on that cell of the tile.
fn lies(lid: u32, on: vec2i) -> bool { return all(on >= vec2i(0)) && all(on < vec2i(4)) && ((lid >> u32(on.x + on.y * 4)) & 1u) == 1u; }

@fragment fn fs(m: Mid) -> Surface {
    let time = g.eye.w;
    let q = (floor(m.at.xy * FINE) + 0.5) / FINE;
    let p = floor(m.at.xy * FINE);
    let u = clamp(q - m.kind.xy, vec2f(0.0), vec2f(1.0));
    let v = mix(mix(m.flow_a.xy, m.flow_a.zw, u.x), mix(m.flow_b.xy, m.flow_b.zw, u.x), u.y) * FAST;
    let rush = mix(mix(m.foam.x, m.foam.y, u.x), mix(m.foam.z, m.foam.w, u.x), u.y);
    // How far the bank is, and it wanders.
    let by = m.meta_.x;
    let r = 1.0 - u;
    var near = min(min(select(9.0, u.x, (by & 1u) != 0u), select(9.0, r.x, (by & 2u) != 0u)), min(select(9.0, u.y, (by & 4u) != 0u), select(9.0, r.y, (by & 8u) != 0u)));
    near = min(near, min(min(select(9.0, length(u), (by & 16u) != 0u), select(9.0, length(vec2f(r.x, u.y)), (by & 32u) != 0u)), min(select(9.0, length(vec2f(u.x, r.y)), (by & 64u) != 0u), select(9.0, length(r), (by & 128u) != 0u))));
    // Where it moves it is the wave that laps at the bank, and nothing else.
    let moves = m.swell.z >= 0.0;
    let reach = 0.05 + 0.3 * noise(q * 1.9 + 3.0) + 0.09 * (hash(p) - 0.5) + select(0.015 * sin(time * 1.3 + q.x * 3.0), -1.5 * m.swell.w, moves);
    let off = near - reach;
    if (off < 0.0) { discard; }
    let dots = bayer(vec2i(p));
    let deep = f32(m.meta_.y) / 200.0;
    var run = 0.5; if (!moves) { run = drift(q, v, time); }
    // Tone: dark where it is deep, light in lines where it runs, white where it breaks.
    let shallow = (1.0 - smoothstep(0.0, 0.42, off)) * 0.9 + (1.0 - smoothstep(0.15, 0.5, deep)) * 0.35;
    var tone = 0.35 + shallow + (run - 0.5) * mix(2.2, 4.4, clamp(length(v) * 0.6 - 0.1, 0.0, 1.0));
    if (moves) {
        // What leans to the light is light; and what is full of air is white.
        tone += dot(m.swell.xy, vec2f(-0.5, -0.85)) * 3.2 + m.swell.w * 5.0;
        tone = mix(tone, 4.4, step(0.1 + 1.05 * hash(p + 0.5), m.swell.z) * (0.72 + 0.28 * step(0.5, hash(p + 9.5) + m.swell.z * 0.4)));
    } else {
        let froth = rush + (0.32 - off * 3.0) * step(off, 0.1);
        tone += froth * (0.7 + 2.6 * run);
    }
    tone = clamp(floor(tone + (dots - 0.5) * select(0.3, 0.1, moves) + 0.5), 0.0, 4.0);
    var color = water(tone);
    // Near the bank its bed shows.
    if (tone < 1.5) { let bed = vec3f(0.075, 0.062, 0.036) * (0.5 + 0.9 * hash(floor(q * 12.0))); color = mix(color, bed * vec3f(0.55, 0.85, 0.8), floor(clamp(shallow * 0.75, 0.0, 0.7) * 3.0 + dots) / 3.0 * 0.75); }
    let c = u32(m.kind.w);
    let own = pow(vec3f(f32(c >> 16u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0, vec3f(2.2));
    // Something else in it: in patches, drawn out as the water goes.
    var slick = 0.0;
    if (m.meta_.w > 0u) {
        let much = mix(mix(m.slick.x, m.slick.y, u.x), mix(m.slick.z, m.slick.w, u.x), u.y);
        slick = step(1.02 - 0.75 * much, run + 0.3 * noise(q * 4.0 - v * time * 0.5));
        color = mix(color, own * (0.75 + 0.5 * step(2.5, tone)), slick * 0.85);
    }
    let e = 0.09;
    let h = noise(q * 5.0 - v * time * 0.4) ;
    let slope = vec2f(noise((q + vec2f(e, 0.0)) * 5.0 - v * time * 0.4) - h, noise((q + vec2f(0.0, e)) * 5.0 - v * time * 0.4) - h);
    let n = normalize(select(vec3f(-slope * 0.55, 1.0), vec3f(-m.swell.xy, 1.0), moves));
    var o: Surface;
    // What stands on it lies still, dry and dull, with an edge on every side that nothing lies beyond; and the water breaks there.
    if (m.lid != 0u) {
        let on = vec2i(u * 3.999);
        let to = u * 4.0 - vec2f(on) - 0.5;
        let side = select(vec2i(0, i32(sign(to.y))), vec2i(i32(sign(to.x)), 0), abs(to.x) > abs(to.y));
        let there = lies(m.lid, on + side);
        let near = max(abs(to.x), abs(to.y));
        if (lies(m.lid, on)) {
            let worn = noise(q * 2.6 + 4.0) + 0.35 * hash(floor(q * 16.0));
            var light_ = 1.7 + 0.6 * floor(worn * 4.0) / 3.0;
            if (abs(worn - 0.62) < 0.03) { light_ = 1.1; }
            if (!there && near > 0.26) { light_ = select(0.75, 4.0, side.x + side.y < 0); }
            o.color = vec4f(own * light_, pack_alpha(0.0, 0.0));
            o.shape = pack_shape(vec3f(0.0, 0.0, 1.0), dot(m.at - g.eye.xyz, g.fwd.xyz));
            return o;
        }
        if (there) {
            if (near > 0.36) { color *= 0.45; } else if (near > 0.1 + 0.25 * noise(q * 6.0 - v * time)) { color = mix(color, vec3f(0.85, 0.9, 0.9), 0.6); }
        }
    }
    let gloss = select(select(0.87, 1.0, g.sun.w > 0.5), 0.2, tone > 2.5);
    o.color = vec4f(color, pack_alpha(0.0, gloss));
    o.shape = pack_shape(n, dot(m.at - g.eye.xyz, g.fwd.xyz));
    return o;
}

/// The bow in it: seen where the sun is behind whoever looks and its light comes back out of the drops, 40 to 43 degrees round from the
/// shadow of their head, violet inside and red outside.
fn bow(way: vec3f) -> vec3f {
    if (g.sun.w < 0.5) { return vec3f(0.0); }
    let k = (degrees(acos(clamp(dot(way, -normalize(g.sun.xyz)), -1.0, 1.0))) - 39.8) / 3.2;
    if (k <= 0.0 || k >= 1.0) { return vec3f(0.0); }
    let hue = clamp(vec3f(1.6) - abs(vec3f(k) - vec3f(0.86, 0.5, 0.16)) * 4.6, vec3f(0.0), vec3f(1.0));
    return hue * sin(k * 3.1416) * 0.75 * smoothstep(0.02, 0.2, luma(g.sunlight.rgb));
}

/// What of a fall is ice.
@fragment fn falling(m: Mid) -> Surface {
    let side = vec2f(m.drop.y, -m.drop.x);
    let drop = m.z.x - m.z.y;
    let front = m.kind.w > 0.5;
    // Across, in the world's own grains, and down, by how long it has been falling: so it stretches as it goes faster.
    let a = (floor(dot(m.at.xy, side) * FINE) + 0.5) / FINE;
    let p = vec2f(floor(dot(m.at.xy, side) * FINE), floor(m.at.z * FINE));
    let fell = (floor((m.z.x - m.at.z) * FINE) + 0.5) / FINE;
    let u = m.uv.x;
    // What is ice hangs from the edge in icicles and stands up from the foot, first where there is most of it, until the two have met.
    let ice = select(mix(m.foam.y, m.foam.z, u * 2.0 - 1.0), mix(m.foam.x, m.foam.y, u * 2.0), u < 0.5);
    if (ice > 0.02) {
        let w = a + select(0.0, 0.53, front);
        // Columns, no two as wide.
        let run_ = w * 3.4 + 2.2 * noise(vec2f(w * 0.8, 4.0));
        let lean = (fract(run_) - 0.5) * 2.0;
        let own = hash(vec2f(floor(run_), 5.0)); let thin_ = abs(fract(w * 4.7 + own) - 0.5) * 2.0;
        let down = fell / drop;
        let long = ice * 1.7 * (0.4 + 0.5 * own + 0.35 * noise(vec2f(w * 1.7, 9.0))) * (1.0 - 0.4 * thin_ * (1.0 - ice));
        var there = down < long || 1.0 - down < ice * 0.75 * (0.3 + 0.9 * own) * (1.0 - 0.3 * thin_);
        var shade = 0.0;
        if (front) {
            // Before that hang curtains of icicles, one under the other, each column's from where it pleases.
            let tier = down * 2.6 + own * 1.7 + 0.35 * noise(vec2f(w * 1.1, 2.0));
            let to = fract(tier) / (0.45 + 0.45 * hash(vec2f(floor(run_), floor(tier))));
            there = there && to < 1.0 - 0.75 * thin_ * smoothstep(0.35, 1.0, to) - 0.25 * lean * lean;
            // It comes out of what is behind it by and by.
            there = there && to > 0.05 + 0.1 * lean * lean;
            shade = 0.9 - 1.5 * to - 1.6 * (1.0 - smoothstep(0.05, 0.4, to));
        }
        if (there) {
            // Round like what has run down and stayed, with knots where it was a drip; snow-white where it stands out, clear and blue in the thick of it.
            let knots = noise(vec2f(w * 5.0, m.at.z * 1.1)) * 0.6 + noise(vec2f(w * 13.0, m.at.z * 3.5)) * 0.4;
            let old = noise(vec2f(w * 0.7, m.at.z * 0.45 + 3.0));
            let tone_ = clamp(floor((1.0 - lean * lean) * 1.5 + knots * 2.6 + old * 2.4 - 1.9 + shade + select(-0.4, 0.5, front) + (hash(p + 3.0) - 0.5) * 0.35), 0.0, 4.0);
            var f: Surface;
            f.color = vec4f(mix(vec3f(0.035, 0.15, 0.25), vec3f(0.4, 0.58, 0.72), tone_ / 4.0) + vec3f(0.22, 0.2, 0.16) * step(3.5, tone_), pack_alpha(0.0, 0.35));
            f.shape = pack_shape(normalize(vec3f(m.drop.xy + side * (lean * 1.3 + (knots - 0.5) * 0.7), 0.1 + 0.5 * (old - 0.5))), dot(m.at - g.eye.xyz, g.fwd.xyz));
            return f;
        }
    }
    // What still runs is no sheet: see `pours`.
    discard;
    return Surface(); // Tint requires an explicit result even when the fragment is discarded.
}

/// Falling water, lump by lump as the rules have them (`gem_core::spate`): each is drawn as so many grains. They leave the lump's
/// middle with a speed of their own each, so it is a smooth strand at first, is drawn out as it goes faster, and tears into drops.
struct Lump {
    @location(0) at: vec4f, // its middle; w: how wide its grains are
    @location(1) v: vec4f,  // tiles a second; w: seconds since it was whole
    @location(2) rgb: vec4f, // what it carries, and how much of that shows
    @location(3) one: vec2u, // a number of its own; how often it has been broken, and from bit 8 on of how many oblongs a block is laid
    @location(4) foot: f32, // how high the water stands there, or the ground
}
/// A block of grains: where on it, and all else the same for the whole of it.
struct Drop {
    @builtin(position) clip: vec4f, @location(0) on: vec2f, // from its middle, in tiles
    @location(1) @interpolate(flat, either) how: vec4f,  // half as wide and as high as it is, how wide a grain is, a number of its own
    @location(2) @interpolate(flat, either) look: vec4f,   // how much of it is air; how far it is torn; how light; 1: the light comes through it
    @location(3) @interpolate(flat, either) rgb: vec4f,  // what else is in it, and how much
    @location(4) @interpolate(flat, either) shape: vec4f,
}
const STRAND: f32 = 0.1667; // seconds between two lumps of one strand
@vertex fn vs_pours(@builtin(vertex_index) i: u32, m: Lump) -> Drop {
    var o: Drop; o.clip = vec4f(0.0, 0.0, 0.0, 1.0);
    let laid = max(m.one.y >> 8u, 1u); let part = i / 6u % laid;
    let k = f32(i / 6u / laid); let one = f32(m.one.x % 4093u);
    let broke = m.one.y & 255u;
    // Fill the strand in layers. Each row crosses the strand, with finer grains along its rim.
    let index = i / 6u / laid;
    let row = index / 3u;
    let across_ = f32(index % 3u) * 0.5;
    let depth = f32((row + index) % 3u) * 0.5;
    let along = (f32(row % 9u) + 0.5) / 9.0;
    let h = vec4f(across_, depth, along, 1.0 - length(vec2f(across_, depth) - 0.5) * 1.3);
    let own = smoothstep(0.0, 14.0, abs(m.v.z));
    let age = m.v.w;
    let flat_ = length(m.v.xy); let out_ = select(vec2f(0.0, 1.0), m.v.xy / max(flat_, 0.001), flat_ > 0.02);
    let side = vec2f(-out_.y, out_.x);
    let whole = broke == 0u;
    var at = m.at.xyz; var air = 0.0; var torn = 1.0; var half_ = vec2f(0.0);
    let big = m.at.w;
    if (whole) {
        // At the lip they lie one on the other, and a few fill it.
        if (k > 2.5 + 26.0 * age) { return o; }
        torn = smoothstep(0.25, 1.1, age + (h.w - 0.5) * 0.4);
        // Some of it left the lip sooner than the middle and some later: by the same fall that is spread out more and more.
        let late = max((h.z - 0.5) * STRAND * 1.4, -age);
        let t = age + late;
        at += vec3f(m.v.xy * late, -7.0 * (t * t - age * age));
        let loose = 0.1 + 0.34 * t * (0.3 + h.w * h.w);
        at += vec3f(side * (h.x - 0.5) * loose * 1.8 + out_ * (h.y - 0.5) * (0.08 + loose), 0.0);
        // Clear and thick at the lip, full of air further down, and what is small first.
        let size = 0.4 + 1.25 * h.w * h.w;
        half_ = big * vec2f(mix(0.17, 0.125 * size, torn), mix(0.2, 0.17 * size + 0.016 * 14.0 * t, torn));
        // What has come right off it.
        if (h.w < 0.22 && torn > 0.15) { half_ = vec2f(0.03, 0.045); }
        air = clamp((t - 0.25) * 0.75 + (own - 0.5) * 0.45 + (0.5 - h.w) * 0.35 * torn, 0.0, 1.0);
    } else if (broke == 200u) {
        // The finest there is: a few single grains round the place, further apart as it hangs.
        if (k > 6.0) { return o; }
        at += (h.xyz - 0.5) * (0.3 + 0.55 * min(age, 2.5));
        air = 0.7 + 0.3 * h.w;
        half_ = vec2f(0.01);
    } else {
        // Thrown out of one place, and wider the longer that is ago: drops, few of them big.
        at += (h.xyz - 0.5) * vec3f(1.0, 1.0, 0.8) * (0.1 + min(age, 0.9) * (0.4 + 0.6 * h.w));
        air = 0.6 + 0.4 * own;
        half_ = vec2f(0.02 + big * 0.075 * h.w * h.w * h.w) * (1.0 - 0.5 * smoothstep(0.3, 1.2, age));
    }
    // What has gone in is in.
    if (at.z < m.foot) { return o; }
    let d = at - g.eye.xyz;
    let z = dot(d, g.fwd.xyz);
    // Right at the eye it would be a board.
    if (z < g.size.z + select(1.1, 0.5 + half_.y, whole)) { return o; }
    // As fine as all else here, and never finer than the picture.
    let grain = max(1.0 / FINE, z * g.right.w * 2.0 / g.size.x);
    let many = max(round(half_ / grain * 2.0), vec2f(1.0));
    half_ = many * grain * 0.5;
    // Its edge is stepped: oblongs of whole grains, one across the other, none quite in the middle. No pixel is thrown away for that,
    // for then a tablet's card can hide nothing behind anything.
    if (part > 0u && min(many.x, many.y) < 2.5) { return o; }
    var from_ = vec2f(0.0); var some = many;
    if (laid > 1u && min(many.x, many.y) > 2.5) {
        let share = select(vec2f(1.0, 0.55), select(vec2f(0.6, 0.82), vec2f(0.34, 1.0), part == 2u), part > 0u);
        some = clamp(round(many * share), vec2f(1.0), many);
        from_ = round((many - some) * mix(vec2f(0.5), h.xy, 0.4));
    }
    // It stands upright and turns to whoever looks.
    let to = d / max(length(d), 0.001);
    let across = normalize(vec3f(-to.y, to.x, 0.0) + vec3f(1e-4, 0.0, 0.0));
    let up = select(cross(across, to), vec3f(0.0, 0.0, 1.0), whole && abs(to.z) < 0.8);
    o.on = (from_ + corner(i % 6u) * some) * grain - half_;
    o.clip = place(at + across * o.on.x + up * o.on.y);
    o.how = vec4f(half_, grain, one + k * 0.37);
    // What is behind, next to the rock, gets less light.
    let behind = dot(at.xy - m.at.xy, to.xy);
    let through = dot(vec3f(out_, 0.0), d) > 0.0 && whole;
    o.look = vec4f(air, torn, 1.0 - clamp(behind * 2.6, 0.0, 0.5) * select(0.0, 1.0, whole), select(0.0, 1.0, through));
    o.rgb = m.rgb;
    // A small drop sends the sun's light back in its colours, if it hangs where that can be seen.
    if (!whole && m.rgb.a == 0.0) { let c = bow(to); o.rgb = vec4f(c, 0.75 * max(c.r, max(c.g, c.b))); }
    o.shape = pack_shape(normalize(vec3f(out_ * select(1.0, -1.0, through) + side * (h.x - 0.5) * 1.2, 0.35)), z);
    return o;
}
@fragment fn pours(m: Drop) -> Surface {
    // Which grain of the block this is.
    let cell = floor((m.on + m.how.xy) / m.how.z + 0.001);
    let mid = ((cell + 0.5) * m.how.z - m.how.xy) / m.how.xy;
    let light = clamp(0.5 + 0.35 * (mid.y - mid.x), 0.0, 1.0);
    let far = dot(mid, mid);
    // White where there is air in it, grain by grain; green and dark where it is thick.
    let air = clamp(m.look.x + (far - 0.45) * 0.07 + (light - 0.5) * 0.34, 0.0, 1.0);
    let tone = clamp(floor(0.8 + air * 3.7), 0.0, 4.0);
    var color = mix(water(tone), vec3f(0.022, 0.098, 0.112) * (0.5 + tone * 0.42), (1.0 - air) * 0.6);
    color = mix(color, vec3f(0.19, 0.41, 0.45) * (0.7 + 0.3 * light), m.look.w * (0.35 * (1.0 - air) + 0.12)) * m.look.z;
    var o: Surface;
    o.color = vec4f(mix(color, m.rgb.rgb, m.rgb.a), pack_alpha(0.0, mix(0.9, 0.15, air)));
    o.shape = m.shape;
    return o;
}

/// How wet one cell of the rock is, 0 to 1: two of them across a tile, eight from the foot of the fall to its lip.
fn wet_(lid: u32, c: vec2i) -> f32 {
    if (c.y > 7) { return 0.0; }
    return f32((lid >> u32(clamp(c.x, 0, 1) * 2 + max(c.y, 0) * 4)) & 3u) / 3.0;
}
/// Rock that drops have struck, grain by grain darker: see `drench`.
@fragment fn soak(m: Mid) -> Surface {
    let along = dot(m.at.xy, abs(vec2f(m.drop.y, m.drop.x)));
    let p = floor(vec2f(along, m.at.z) * FINE);
    let q = vec2f(fract((p.x + 0.5) / FINE) * 2.0, ((p.y + 0.5) / FINE - m.z.w) / max(m.z.z - m.z.w, 0.1) * 8.0) - 0.5;
    let c = vec2i(floor(q)); let f = q - floor(q);
    let k = mix(mix(wet_(m.lid, c), wet_(m.lid, c + vec2i(1, 0)), f.x), mix(wet_(m.lid, c + vec2i(0, 1)), wet_(m.lid, c + vec2i(1, 1)), f.x), f.y);
    let wet = floor(k * 3.0 + bayer(vec2i(p))) / 3.0;
    // It is multiplied with what is there: dry rock is left as it is.
    var o: Surface;
    o.color = vec4f(mix(vec3f(1.0), vec3f(0.13, 0.17, 0.19), min(wet, 1.0)), 1.0);
    o.shape = vec4f(1.0);
    return o;
}
