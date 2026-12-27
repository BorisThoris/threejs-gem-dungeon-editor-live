// Grains: every one a square that faces the eye, on the picture's own pixels, with a depth and a normal of its own.
// Loose ones come as squares (`vs`); bodies and props are posed here from their figure's slots (`vs_body`).
struct In {
    @location(0) at: vec4u,   // place, in 512ths of a unit, the height from 8 below; w: side in 4096ths, and in the top two bits how soon distance drops it
    @location(1) rgb: vec4f,  // a: how much of it shines by itself
    @location(2) face: vec4u, // normal; w: how it burns, and its gloss, four bits each
}
struct Mid { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) color: vec4f, @location(1) @interpolate(flat, either) shape: vec4f }
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }

// Every figure's slots (place, part, normal, gloss, colour, glow); where each part is this frame, three rows of a matrix;
// four texels for each thing drawn, after a first four that say how many there are; and the skins of touched bodies, as
// `state.rs` has them.
@group(2) @binding(0) var slots: texture_2d<u32>;
@group(2) @binding(1) var bones: texture_2d<f32>;
@group(2) @binding(2) var heads: texture_2d<u32>;
@group(2) @binding(3) var skins: texture_2d<u32>;
fn texel(i: u32) -> vec2i { return vec2i(i32(i & 2047u), i32(i >> 11u)); }
fn head(b: u32, k: u32) -> vec4u { return textureLoad(heads, texel(b * 4u + k), 0); }

/// How wide a leaf may be, in pixels of a picture 640 wide.
const LEAF_WIDE: f32 = 4.0;
/// `LASTS` in `tuning::season`.
const PETAL_LASTS: i32 = 57;
// The square for a grain at p facing n, `side` across in the world when seen square on, at most `most` pixels of the scene. `seed` picks its flicker when it burns.
fn square(i: u32, p: vec3f, n: vec3f, side: f32, rgb: vec3f, glow_in: f32, burn: u32, gloss: u32, seed: f32, most: f32, leaf: u32) -> Mid {
    var o: Mid;
    o.clip = vec4f(0.0, 0.0, 0.0, 1.0);
    let d = p - g.eye.xyz;
    let z = dot(d, g.fwd.xyz);
    let away = length(d);
    if (z < g.size.z + 0.05) { return o; }
    let zoom = g.size.x * 0.5 / g.right.w / z;
    // Where a surface tilts away its rows spread out in depth; squares there grow until they meet, or the picture has holes
    // in it. Very near, the rows are many pixels apart and must only just meet, or the shape goes to mush.
    let tilt = min(1.18 / max(abs(dot(n, d)) / away, 0.5), 1.7);
    // Away from the middle of a wide view things are drawn out sideways, and nearer than arm's length that opens gaps
    // between planks: there a grain is as wide as its own square of the surface comes out.
    let out_x = g.right.xyz - g.fwd.xyz * (dot(d, g.right.xyz) / z);
    let out_y = g.up.xyz - g.fwd.xyz * (dot(d, g.up.xyz) / z);
    let drawn = max(length(out_x - n * dot(out_x, n)), length(out_y - n * dot(out_y, n)));
    let full = max(tilt / 1.22, mix(0.84, 1.0, smoothstep(0.8, 1.6, z)));
    // Rounded up to a whole pixel they overlap a little; where pixels are fine that is next to nothing, and light would come through.
    let more = 0.3 * (finer() - 1.0) * (1.0 - smoothstep(1.4, 2.2, z));
    let s = clamp(ceil(side * mix(max(full, drawn), full, smoothstep(1.4, 2.2, z)) * zoom + more), 1.0, most);
    let mid = (vec2f(dot(d, g.right.xyz) / g.right.w, -dot(d, g.up.xyz) / g.up.w) / z * 0.5 + 0.5) * g.size.xy;
    var px = floor(mid - s * 0.5 + 0.5) + corner(i) * s;
    if (leaf == 2u) {
        // A needle: thin, three times as long as a leaf is wide, and it points the way it faces. Too small to slant, it is upright or lies.
        var way = vec2f(dot(n, g.right.xyz), -dot(n, g.up.xyz));
        way /= max(length(way), 0.35);
        let c = corner(i) - 0.5;
        if (s >= 4.0) { px = floor(mid + (way * c.y * 2.6 + vec2f(-way.y, way.x) * c.x * 0.45) * s + 0.5); }
        else { let long = max(floor(s * 1.7), 1.0); let wide = max(floor(s * 0.6), 1.0); px = floor(mid + 0.5) + corner(i) * select(vec2f(wide, long), vec2f(long, wide), abs(way.x) > abs(way.y)); }
    }
    if (leaf == 1u && s >= 4.0) {
        // Near enough to have a shape: a blade with a point, most of them hanging, about as much of it as there was of the square.
        let turn = hash(vec2f(seed, 11.0)) * 6.2832;
        let tip = normalize(vec2f(cos(turn), abs(sin(turn)) + 0.25 * sin(turn * 3.0) + 0.2));
        let side_ = vec2f(-tip.y, tip.x);
        let c = corner(i);
        let at = select(select(side_ * -0.55, side_ * 0.55, c.x > 0.5), select(tip * -0.6, tip * 1.05, c.x < 0.5), abs(c.x - c.y) < 0.5);
        px = floor(mid + at * s + 0.5);
    }
    o.clip = vec4f(px / g.size.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), depth_of(z), 1.0);
    var c = to_linear(rgb) * 0.85;
    var glow = glow_in;
    if (burn > 0u) {
        // Flame licks up over it in patches; between them it is charred, and the shape of the thing can still be read.
        let t = floor(g.eye.w * 11.0) / 11.0;
        let lick = noise(vec2f((p.x + p.y) * 6.0, p.z * 4.5 - t * 2.6)) * 0.8 + hash(vec2f(seed, t * 40.7)) * 0.2;
        let k = lick * (0.8 + 0.25 * f32(burn) / 15.0);
        c = select(select(select(select(c * 0.13, vec3f(0.42, 0.028, 0.008), k > 0.4), vec3f(0.8, 0.12, 0.01), k > 0.5), vec3f(1.0, 0.27, 0.02), k > 0.63), vec3f(1.0, 0.52, 0.1), k > 0.78);
        glow = select(0.0, 0.1 + 0.6 * k, k > 0.4);
    }
    o.color = vec4f(c, pack_alpha(glow, f32(gloss) / 15.0));
    o.shape = pack_shape(n, z);
    return o;
}

// How hot, in the bank's steps, to its colour and how much it shines: `shines` in `bank.rs`.
struct Hot { rgb: vec3f, glow: f32 }
fn shines(rgb: vec3f, heat: f32) -> Hot {
    if (heat < 100.0 || heat > 200.0) { return Hot(rgb, 0.0); }
    let k = (heat - 100.0) / 100.0;
    let low = vec3f(204.0, 52.0, 18.0) / 255.0;
    let hot = select(mix(low, vec3f(255.0, 136.0, 40.0) / 255.0, k * 2.0 - 1.0), mix(vec3f(96.0, 22.0, 16.0) / 255.0, low, k * 2.0), k < 0.5);
    // Its own light and dark still show in it.
    let lit = min(0.3 + 1.4 * (rgb.r + rgb.g + rgb.b) / 3.0, 1.1);
    return Hot(min(mix(rgb, hot * lit, 0.4 + 0.6 * k), vec3f(1.0)), (20.0 + 80.0 * k) / 255.0);
}

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    o.clip = vec4f(0.0, 0.0, 0.0, 1.0);
    let p = vec3f(v.at.xyz) / 512.0 - vec3f(0.0, 0.0, 8.0);
    let d = p - g.eye.xyz;
    let away = length(d);
    let n = normalize(vec3f(v.face.xyz) - 127.0);
    // Far off, half of them stand for all, and then a quarter.
    let rank = v.at.w >> 14u;
    let far = select(0u, 1u, away > 7.0) + select(0u, 1u, away > 13.0);
    if (dot(n, d) > 0.02 * away || (far == 1u && rank > 1u) || (far == 2u && rank > 0u)) { return o; }
    let side = f32(v.at.w & 16383u) / 4096.0 * select(select(1.0, 1.42, far == 1u), 2.0, far == 2u);
    if (g.wet.x > 0.5 && v.rgb.a > 0.99) {
        o = square(i, p, n, side * 1.22, v.rgb.rgb, 1.0, 0u, 0u, 0.0, 1e4, 0u);
        o.color.a = pack_marked(1.0, 0.0);
        return o;
    }
    // A spark is a speck however near it is. What a flame is made of is as large as it is, or its body would come apart close by.
    if (v.face.w == 240u) { return square(i, p, n, side * 1.22, v.rgb.rgb, v.rgb.a, 0u, 0u, 0.0, 1e4, 0u); }
    return square(i, p, n, side * 1.22, v.rgb.rgb, v.rgb.a, v.face.w >> 4u, v.face.w & 15u, f32(v.at.x & 1023u) + f32(v.at.z & 1023u) * 0.37, select(select(1e4, 8.0, (v.face.w >> 4u) > 0u), 2.0, v.rgb.a > 0.5) * finer(), 0u);
}

@vertex fn vs_body(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Mid {
    var o: Mid;
    o.clip = vec4f(0.0, 0.0, 0.0, 1.0);
    // Which thing this grain is of: the last whose first grain is not after it.
    var lo = 1u;
    var hi = textureLoad(heads, vec2i(0, 0), 0).x;
    for (var step = 0u; step < 12u; step++) {
        if (lo >= hi) { break; }
        let m = (lo + hi + 1u) / 2u;
        if (head(m, 0u).x <= k) { lo = m; } else { hi = m - 1u; }
    }
    let h0 = head(lo, 0u);
    var j = k - h0.x;
    // A small piece of something grown has a skin of its own grains only, and it says which slot each is.
    var both = vec2u(0u);
    if (h0.w != 0xffffffffu) {
        both = textureLoad(skins, texel((h0.w & 0x3fffffffu) + j), 0).xy;
        if ((h0.w >> 30u) == 1u) { j = both.y >> 13u; }
    }
    let s = textureLoad(slots, texel(h0.y + j), 0);
    var rgb = vec3f(f32(s.w & 255u), f32((s.w >> 8u) & 255u), f32((s.w >> 16u) & 255u)) / 255.0;
    var heat = 0u;
    var gloss = (s.z >> 24u) & 15u;
    let thin = (s.y >> 31u) != 0u;
    let blade = thin && gloss == 1u;
    var glow = select(f32(s.w >> 24u) / 255.0, 0.0, blade);
    var holds = false;
    if (h0.w != 0xffffffffu) {
        let q = both.x;
        if ((q >> 31u) == 0u) { return o; }
        rgb = vec3f(f32(q & 255u), f32((q >> 8u) & 255u), f32((q >> 16u) & 255u)) / 255.0;
        gloss = both.y & 15u;
        glow = f32((both.y >> 4u) & 255u) / 255.0;
        holds = ((both.y >> 12u) & 1u) != 0u;
        heat = ((q >> 24u) & 127u) * 2u;
        let h = shines(rgb, f32(heat));
        rgb = h.rgb;
        glow = max(glow, h.glow);
    }
    let local = vec3f(f32(s.x & 65535u), f32(s.x >> 16u), f32(s.y & 65535u)) / 4096.0 - 8.0;
    let normal = (vec3f(f32(s.z & 255u), f32((s.z >> 8u) & 255u), f32((s.z >> 16u) & 255u)) - 127.0) / 127.0;
    let b = (h0.z + ((s.y >> 16u) & 0x7fffu)) * 3u;
    let r0 = textureLoad(bones, texel(b), 0);
    let r1 = textureLoad(bones, texel(b + 1u), 0);
    let r2 = textureLoad(bones, texel(b + 2u), 0);
    // Each texel is one of the part's axes, which together need not be a rotation, and one coordinate of where it is.
    let ax = r0.xyz;
    let ay = r1.xyz;
    let az = r2.xyz;
    var p = vec3f(r0.w, r1.w, r2.w) + ax * local.x + ay * local.y + az * local.z;
    // Inside what is solid: it has no face of its own, and where it is broken open it is rough.
    let core = dot(normal, normal) < 0.01;
    let rough = vec3f(hash(vec2f(f32(j), 1.7)), hash(vec2f(f32(j), 5.3)), hash(vec2f(f32(j), 9.1))) - 0.5;
    let own = select(normal, rough, core);
    var n = normalize(ax * own.x + ay * own.y + az * own.z);
    let h1 = head(lo, 1u);
    let h2 = head(lo, 2u);
    let h3 = head(lo, 3u);
    let flags = h2.w;
    // In the hand these parts have a solid surface in place of their grains.
    if ((flags & 4u) != 0u && ((s.y >> 16u) & 0x7fffu) < (flags >> 24u)) { return o; }
    // What it does in the wind, and how deep snow lies on it: `sways_and_bears`.
    let sways = fract(bitcast<f32>(h3.z)); let snow = floor(bitcast<f32>(h3.z)) / 100.0;
    let needle = blade && (s.z >> 29u) == 7u;
    let petal = thin && !blade && (s.z >> 29u) == 7u;
    if (petal) {
        // It is out for so many steps of an opening leaf, and its slot says at which it lets go.
        let stays = i32(s.w >> 24u) + 1 - i32(flags >> 24u);
        if ((flags >> 24u) == 0u || stays <= 0 || stays > PETAL_LASTS) { return o; }
        glow = 0.0;
    }
    var grown = 1.0;
    if (blade && (flags & 4u) == 0u && (flags >> 24u) != 0u) {
        // The same lifetime that lets this leaf into the crown's shadow.
        let age = (flags >> 24u) - 1u;
        let opens = ((s.w >> 24u) & 15u) * 8u;
        let falls = 128u + (s.w >> 28u) * 8u;
        if (age <= opens || age >= falls) { return o; }
        grown = clamp(f32(age - opens) * (5.0 / 127.0), 0.3, 1.0);
        // The green goes, and what was under it shows: gold where the leaf was pale, rust where it was dark.
        let turned = clamp(((f32(age) - 127.0) / f32(falls - 127u) - 0.25) * 2.0, 0.0, 1.0);
        rgb = mix(rgb, mix(vec3f(0.24, 0.10, 0.05), vec3f(0.90, 0.66, 0.18), smoothstep(0.1, 0.7, max(rgb.r, rgb.g))), floor(turned * 4.0) / 4.0);
    }
    if (sways > 0.0) {
        // A tree gives with the wind, more the higher up, and its leaves do not all go at once.
        let up = max(p.z - bitcast<f32>(h3.w), 0.0);
        let b = blows_at(p.xy);
        let own = hash(vec2f(f32(j), 7.0));
        p += vec3f(b * (sways * up * up + 0.004 * sin(g.eye.w * (4.0 + 3.0 * own) + own * 40.0) * min(up, 1.0)), 0.0);
        rgb *= 1.0 - 0.2 * g.soak.x;
    }
    // It stays on what is level enough, more of it the more level, and a bough holds it better than a plank. It goes with the grain it lies on.
    if (snow > 0.0 && !core && n.z > select(0.6, 0.3, sways > 0.0) && snow * n.z > 0.3) { rgb = vec3f(0.92, 0.94, 0.965); p.z += 0.06 * snow; }
    if ((flags & 8u) != 0u) { rgb *= 0.2; }
    if (p.z > bitcast<f32>(h2.z)) { return o; }
    // It is turned to whoever looks, lamp in hand, so it would outshine the face.
    if (core) { n = normalize(n + 1.2 * normalize(g.eye.xyz - p)); rgb *= 0.55; }
    if (thin) {
        // A leaf has no back. What falls on its far side comes through it, yellower and less of it.
        if (dot(n, g.sun.xyz) < 0.0) { n = -n; rgb *= vec3f(1.05, 0.95, 0.5); }
    } else if (dot(n, g.eye.xyz - p) <= 0.0) {
        // Through a hole the far side shows from inside, in the dark.
        if ((flags & 2u) == 0u) { return o; }
        n = -n;
        rgb /= 3.0;
        glow = 0.0;
    }
    let age = bitcast<f32>(h1.w);
    if (age < 0.22) {
        // A wave runs out from where it was hit and takes the grains with it.
        let off = (length(p - bitcast<vec3f>(h1.xyz)) - age * 7.0) * 4.0;
        let w = (1.0 - age / 0.22) / (1.0 + off * off);
        p += n * (0.11 * w);
        glow = max(glow, w * 90.0 / 255.0);
    }
    // What was struck shows it, where it was struck, for two pictures.
    let flash = bitcast<f32>(h2.x) * select(0.0, 1.0 - smoothstep(0.1, 0.34, length(p - bitcast<vec3f>(h1.xyz))), age < 0.034);
    rgb += (1.0 - rgb) * flash;
    if ((flags & 1u) != 0u && glow > 60.0 / 255.0) { rgb = vec3f(40.0, 35.0, 38.0) / 255.0; glow = 0.0; }
    glow = min(glow + bitcast<f32>(h2.y), 1.0);
    let burn = select(0u, clamp((heat - 200u) / 4u, 1u, 15u), heat > 200u);
    if ((flags & 4u) != 0u) {
        // What is held sits right against the lantern: darker stuff, and only the flame itself shining, or it all burns to white.
        rgb *= 0.55;
        glow = select(glow * 0.3, glow * 0.55, glow > 0.8);
        // What in it holds warmth, and has been through fire.
        if (holds) { let h = shines(rgb, bitcast<f32>(h3.y)); rgb = h.rgb; glow = max(glow, h.glow * 0.6); }
    }
    // Sick with poison: some of its grains show violet.
    let sick = f32((flags >> 4u) & 15u) / 15.0;
    if (hash(vec2f(f32(j), 7.0)) < sick * 0.7) { rgb = mix(rgb, vec3f(116.0, 52.0, 150.0) / 255.0, 0.65); }
    // Wet through: darker, and it shines. It dries from the top, and the last of it is low down, where it runs to.
    let wet = f32((flags >> 8u) & 255u) / 255.0;
    if (wet > 0.0 && burn == 0u) {
        let high = (p.z - bitcast<f32>(h3.w)) / bitcast<f32>(h3.y);
        let k = clamp((wet * 1.7 - high) * 3.0 - 0.5 * hash(vec2f(f32(j), 3.0)), 0.0, 1.0);
        rgb *= 1.0 - 0.38 * k; gloss = max(gloss, u32(9.0 * k));
    }
    if (((s.z >> 28u) & 1u) != 0u) {
        // What lives in old bark shines by night, faintly until somebody comes; then it wakes from where they stand outwards.
        let awake = f32((flags >> 16u) & 15u) / 15.0;
        let reach = awake * 13.0;
        let there = 1.0 - smoothstep(reach - 4.0, reach + 0.01, distance(p, g.eye.xyz));
        let breath = select(0.8 + 0.2 * sin(g.eye.w * 1.3 - p.z * 1.1 + f32(j % 7u) * 0.35), 1.0, g.wet.z > 0.5);
        // No two of them are as bright, and by day it is a green stain in the bark and no more.
        let own = 0.6 + 0.4 * hash(vec2f(f32(j), 13.0));
        let lit = (0.3 + 0.7 * there * awake) * breath * own * (1.0 - smoothstep(0.15, 0.55, g.soak.w));
        rgb *= 0.3 + 0.7 * sqrt(lit);
        glow *= lit;
    }
    // A leaf is no piece of a surface that has to stay closed where it tilts away.
    let lean = min(1.18 / max(abs(dot(n, normalize(p - g.eye.xyz))), 0.5), 1.7);
    // From afar a trunk keeps more of its grains than its leaves do, and each is less wide. So are those of the boughs and twigs, though they
    // are no more: wood as wide as leaves are from there is a flat square among them.
    let stem = select(1.0, 1.0 - f32((flags >> 20u) & 15u) / 30.0, !blade && !petal && !core);
    // A leaf or a twig that hangs before the eye does not fill it: it dwindles as it comes near, and one looks past it.
    if (thin && (flags & 4u) == 0u) {
        let near = smoothstep(0.4, 1.8, distance(p, g.eye.xyz));
        if (near <= 0.0) { return o; }
        grown *= near;
    }
    let own_side = select(1.0, 1.18 / lean, thin) * grown * stem;
    // However few of them there are, one is no wider than this on the screen, but near.
    let most = select(1e4, LEAF_WIDE * g.size.x / 640.0 * max(1.0, 5.0 / distance(p, g.eye.xyz)), thin && (flags & 4u) == 0u);
    var o2 = square(i, p, n, own_side * bitcast<f32>(h3.x) * select(1.0, 1.65, core) * select(1.0 + 0.25 * f32(s.z >> 29u), 1.0, needle || petal), rgb, glow, burn, gloss, f32(j), most, select(select(0u, 1u, blade), 2u, needle));
    // Under a lens a skin is what the lens says and nothing else.
    if (g.wet.x > 0.5 && h0.w != 0xffffffffu && (flags & 4u) == 0u) { o2.color.a = pack_marked(1.0, 0.0); }
    // What the player holds is in front of everything, walls too, but lit where it really is.
    if ((flags & 4u) != 0u) { o2.clip.z *= 0.02; }
    return o2;
}
@fragment fn fs(m: Mid) -> Surface { return Surface(m.color, m.shape); }
