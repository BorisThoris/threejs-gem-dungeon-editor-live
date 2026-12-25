// Light, added up one flame at a time into a buffer of its own; a: only what glances off, for what is wet. t0: colour, t1: shape
struct In { @location(0) at: vec4f, @location(1) color: vec4f, @location(2) box: vec4f, @location(3) ends: f32 } // x, y, height, radius; rgb, width of the flame; where on the screen it can fall; how far off it is seen
struct Mid { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) at: vec4f, @location(1) @interpolate(flat, either) color: vec4f, @location(2) @interpolate(flat, either) ends: f32 }

/// How far the lamp in the hand hangs at the least from the face of what it shines on, as far as the slant of its light goes. Drawn back
/// from a wall it hangs a finger's breadth from the stone and would only graze it, and whoever is pressed against a wall sees nothing else.
/// Only within `HANGS_NEAR` in full, and no more from `HANGS_FAR` on: a body at arm's length keeps the shades that give it its shape.
const HANGS_OFF: f32 = 0.9;
const HANGS_NEAR: f32 = 0.6;
const HANGS_FAR: f32 = 1.2;
/// What is left at the least of its light on what is close to it: as much as there is three steps off.
const HELD_LEAST: f32 = 0.4;

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    o.clip = vec4f(mix(v.box.xy, v.box.zw, corner(i)), 0.0, 1.0);
    o.at = v.at; o.color = v.color; o.ends = v.ends;
    return o;
}
@fragment fn fs(m: Mid) -> @location(0) vec4f {
    // One pixel of the scene stands for as many as the light is coarser by.
    let px = vec2i(m.clip.xy) * i32(g.fine.w);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    if (far <= 0.0) { discard; } // nothing was drawn here
    let n = normal_of(shape);
    let p = (vec3f(texel_of(g.eye.xyz + ray(vec2f(px) + 0.5) * far, n)) + 0.5) / PPU;
    let to = m.at.xyz - p;
    let r = m.at.w;
    let d2 = dot(to, to);
    if (d2 > min(r * r, m.ends * m.ends)) { discard; }
    let l = normalize(to);
    let wrap = 0.12;
    let off = select(0.0, max(HANGS_OFF * (1.0 - smoothstep(HANGS_NEAR, HANGS_FAR, sqrt(d2))) - dot(to, n), 0.0), m.color.a < 0.0);
    let slant = dot(n, normalize(to + n * off));
    let own = textureLoad(t0, px, 0);
    // Into snow light goes some way and comes out on every side: how it stands to the lamp hardly matters.
    let white = white_of(own.rgb);
    var facing = max((slant + wrap) / (1.0 + wrap), 0.0);
    if (white > 0.0) { facing = mix(facing, max((slant + 0.4) / 1.4, 0.0), white); }
    let gloss = gloss_of(own.a);
    // Falling water: light behind it comes through.
    if (sheer(gloss, n)) { facing = max(facing, 0.2 + 0.45 * abs(dot(n, l))); }
    if (facing <= 0.0 && gloss < 0.1) { discard; }
    // A soft edge: a few rays to different parts of the flame.
    let from_ = p + n * vec3f(0.1, 0.1, 0.02);
    let across = normalize(vec2f(-to.y, to.x) + vec2f(1e-4, 0.0)) * abs(m.color.a) * (1.0 + 3.0 * white);
    // Light creeps on in snow, so no shadow on it has a sharp edge.
    let shift = (bayer3(texel_of(p, n)) - 0.5) * white;
    let rays = i32(g.size.w);
    // The lamp in the hand is where the air is parted.
    let clear = select(1.0, parted_to(sqrt(d2)), m.color.a < 0.0);
    var open = 0.0;
    for (var k = 0; k < rays; k++) {
        let f = (f32(k) + 0.5 + shift) / f32(rays) * 2.0 - 1.0;
        // What the air on the way keeps is seen there: air.wgsl.
        let got = passes(from_, vec3f(m.at.xy + across * f, m.at.z), most_of(m.color.a));
        open += got.x * exp(-got.y * clear);
    }
    open /= f32(rays);
    if (open <= 0.0) { discard; }
    let flat2 = max(dot(to.xy, to.xy), 1e-4);
    for (var k = 0; k < 8; k++) {
        let b = g.movers[k];
        if (b.z <= 0.0) { break; }
        let c = b.xy - from_.xy;
        // A body never shades itself, nor a light it carries.
        if (dot(c, c) < b.z * b.z * 1.9 || distance(b.xy, m.at.xy) < b.z + 0.4) { continue; }
        let u = dot(c, to.xy) / flat2;
        let h = mix(p.z, m.at.z, u);
        if (u > 0.0 && u < 1.0 && h < b.w) {
            let two = g.under[k / 2];
            let own = select(two.xy, two.zw, k % 2 == 1);
            let soft = 0.04 + abs(m.color.a) * u;
            // As with what stands (`past`): close to the lamp in the hand a body hides no more than that allows.
            let wide = min(b.z, most_of(m.color.a) * (1.0 - u) * sqrt(flat2));
            if (h > own.x) { open *= 1.0 - own.y * (1.0 - smoothstep(wide - soft, wide + soft, length(c - to.xy * u))); }
        }
    }
    let k = d2 / (r * r);
    let fade = (1.0 - k) * (1.0 - k) / (1.0 + 2.5 * k) * running_out(sqrt(d2), m.ends);
    // A lamp in the hand would burn out whatever comes close to it; eyes would have narrowed.
    // What reaches less far than a torch does so from nearer by, or a gem on the floor would light nothing.
    let small = min(r / 5.9, 1.0);
    let held = select(0.12 + 0.88 * smoothstep(0.2 * small, 2.6 * small, sqrt(d2)), max(0.22 + 0.78 * smoothstep(0.5, 9.5, sqrt(d2)), HELD_LEAST), m.color.a < 0.0);
    let half_ = normalize(l + normalize(g.eye.xyz - p));
    var spec = pow(max(dot(n, half_), 0.0), 8.0 + 60.0 * gloss) * gloss * 1.4;
    // Wet ground is grains, some coarse and most fine, and each lies a little its own way: the few that happen to face half way
    // between lamp and eye throw the flame back whole, near as pale as its core. Between a lamp and the eye there are more of those
    // than to the sides, and so it makes a street by itself. Further off, where many grains share a pixel, it shows what they come
    // to together: how many of them lie the way it takes. Some lie any way at all and are rounder and duller, or a lamp in the hand,
    // which shines from where one looks, would find none; snow has none of those. Pools and glaze are smooth: they mirror (compose.wgsl).
    var street = 0.0; var pale = 0.0;
    if (n.z > 0.75 && gloss > 0.12 && gloss < 0.45) {
        let coarse = floor(p.xy * PPU * 0.5);
        let grain = select(floor(p.xy * PPU), coarse + 0.5, hash(coarse + 17.0) > 0.72);
        let lies = (vec2f(hash(grain), hash(grain + 41.3)) + vec2f(hash(grain + 7.9), hash(grain + 83.1)) - 1.0) * 0.46;
        let own = hash(grain + 5.7);
        let any_way = gloss > 0.28 && hash(grain + 63.0) > select(0.9, 0.7, m.color.a < 0.0);
        let up = 0.1 + 0.9 * sqrt(hash(grain + 7.9)); let round = TAU * hash(grain);
        let face = select(normalize(n + vec3f(lies, 0.0)), vec3f(vec2f(cos(round), sin(round)) * sqrt(1.0 - up * up), up), any_way);
        let one = smoothstep(0.4, 0.8, pow(max(dot(face, half_), 0.0), select(200.0, 60.0, any_way))) * (0.25 + 1.5 * own * own) * select(1.0, 0.45, any_way);
        let slope = half_.xy / max(half_.z, 0.05) - n.xy / n.z;
        let away = distance(p, g.eye.xyz);
        let many = select(smoothstep(3.0, 8.0, away), smoothstep(7.0, 11.0, away), any_way);
        street = mix(one, 0.09 * exp(-dot(slope, slope) * 14.0), many) * gloss * 45.0;
        pale = mix(select(0.15 + 0.6 * own, 0.2 * own, any_way), 0.6, many);
    }
    let warm = m.color.rgb * select(1.0, 0.8 + (1.1 + 2.2 * smoothstep(3.0, 11.0, sqrt(d2))) * g.hand_color[0].a * beam(normalize(p - g.eye.xyz)), m.color.a < 0.0);
    let back = mix(warm, vec3f(max(warm.r, max(warm.g, warm.b))), pale);
    return vec4f((warm * (facing + spec) + back * street) * held * fade * open / g.out_.y,
        luma(m.color.rgb) * held * (spec + street) * fade * open / g.out_.y);
}
