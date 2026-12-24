// The swarm, drawn: one square per grain, as big as a grain and never under a pixel, on the picture's own grid. Lit like
// everything else unless it is hot enough to be its own light.
struct Swarm { step: vec4f, origin: vec4f, shift: vec4f, shot: vec4f, way: vec4f }
@group(2) @binding(0) var<uniform> s: Swarm;
@group(2) @binding(1) var ta: texture_2d<f32>;
@group(2) @binding(2) var tb: texture_2d<f32>;
@group(2) @binding(3) var tc: texture_2d<f32>;

const GRAIN: f32 = 1.0 / 24.0;
struct Mid { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) color: vec4f, @location(1) @interpolate(flat, either) at: vec2f }

/// Flame from white at the wick to a dull red at its tips.
fn fire(h: f32) -> vec3f {
    let x = clamp(h, 0.0, 1.0);
    return select(select(vec3f(0.50, 0.14, 0.19), vec3f(0.79, 0.21, 0.12), x > 0.2), select(select(vec3f(0.94, 0.44, 0.12), vec3f(1.0, 0.68, 0.23), x > 0.6), vec3f(1.0, 0.89, 0.54), x > 0.85), x > 0.4);
}

@vertex fn draw(@builtin(vertex_index) i: u32, @builtin(instance_index) id: u32) -> Mid {
    var o: Mid; o.clip = vec4f(2.0, 2.0, 2.0, 1.0);
    let wide = u32(s.step.z);
    // Counted from the oldest live slot (shift.w), round the ring.
    let slot = (u32(s.shift.w) + id) % (wide * u32(s.step.w));
    let px = vec2i(i32(slot % wide), i32(slot / wide));
    let a = textureLoad(ta, px, 0); let c = textureLoad(tc, px, 0);
    let code = u32(round(c.a * 255.0)); let kind = code & 3u; let life = f32(code >> 2u) * 0.15;
    if (a.w >= life) { return o; }
    let heat = textureLoad(tb, px, 0).w;
    let u = a.w / life;
    // Drawn by its middle, so one lying on the floor sits on it rather than half in it, behind the floor's depth.
    let w = a.xyz + s.origin.xyz + vec3f(0.0, 0.0, GRAIN * 0.6);
    let q = place(w);
    if (q.w < 0.15) { return o; }
    var rgb = c.rgb; var own = 0.0; var size = 1.0; var show = 1.0 - smoothstep(0.75, 1.0, u);
    let smoke = kind == 3u || (kind == 0u && heat < 0.3);
    if (smoke) { rgb = mix(select(vec3f(0.24, 0.21, 0.23), c.rgb, kind == 3u), vec3f(0.13, 0.12, 0.14), u * select(1.0, 0.4, kind == 3u && c.r > 0.5)); size = 1.0 + u * 1.5; show *= 0.55 * (1.0 - u);
        // What has just come out hangs together in puffs yet, and is air like the rest once it has spread.
        if (kind == 3u) { size *= 1.0 + 1.2 * heat; show *= 1.0 + 0.6 * heat; }
        // What has just burnt out still hangs by its flame, which lights it: `lit` only knows the light on what lies behind.
        if (kind == 0u) { let warm = smoothstep(0.0, 0.3, heat); rgb = mix(rgb, fire(0.0), warm); own = mix(0.6 * (1.0 - u), 1.0, warm); } }
    else if (kind == 2u) { size = 0.55 + 0.75 * hash(vec2f(f32(slot % 251u), f32(slot % 83u))); }
    else if (kind == 0u) { rgb = fire((heat - 0.3) / 0.7); own = 1.0; }
    else if (kind == 1u) { rgb = select(mix(c.rgb, fire(heat * 2.0), smoothstep(0.08, 0.3, heat)), fire(heat), heat > 0.5); own = smoothstep(0.1, 0.4, heat); }
    let at = vec2f((q.x / q.w * 0.5 + 0.5) * g.size.x, (0.5 - q.y / q.w * 0.5) * g.size.y);
    // Specks stay specks up close: sparks 2 virtual pixels at most, flame 3, smoke 4. Crumbs are bits of a thing: some big, some small.
    let cap = select(select(select(3.0, 2.0, kind == 1u), 7.0, kind == 2u), select(4.0, 4.0 + 2.0 * heat, kind == 3u), smoke);
    let side = clamp(round(GRAIN * size * g.size.y * 0.5 / g.up.w / q.w), speck_wide(), cap * finer());
    let corner = floor(at - side * 0.5 + 0.5) + vec2f(f32(i & 1u), f32(i >> 1u)) * side;
    o.clip = vec4f(corner.x / g.size.x * 2.0 - 1.0, 1.0 - corner.y / g.size.y * 2.0, depth_of(q.w), 1.0);
    o.color = vec4f(rgb, own); o.at = vec2f(q.w, show);
    return o;
}
@fragment fn lit(m: Mid) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let p = g.eye.xyz + ray(m.clip.xy) * m.at.x;
    if (m.at.y * gets_here(p) <= bayer_big(px)) { discard; }
    let light = light_at(px).rgb * g.out_.y + g.amb.rgb * 0.6 + vec3f(1.0, 0.7, 0.4) * beam(normalize(p - g.eye.xyz)) * g.hand_color[0].a * 0.8 / (1.0 + m.at.x * 0.25);
    return vec4f(to_linear(m.color.rgb) * mix(light, vec3f(2.2), m.color.a) / g.out_.y, 1.0);
}

// Births: one point per new grain, put straight into its texel.
struct Seed { @location(0) a: vec4f, @location(1) b: vec4f, @location(2) c: vec4f, @location(3) slot: u32 }
struct Born { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) a: vec4f, @location(1) @interpolate(flat, either) b: vec4f, @location(2) @interpolate(flat, either) c: vec4f }
@vertex fn seed(v: Seed) -> Born {
    let wide = u32(s.step.z);
    let at = (vec2f(f32(v.slot % wide), f32(v.slot / wide)) + 0.5) / s.step.zw;
    var o: Born;
    o.clip = vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    o.a = v.a; o.b = v.b; o.c = v.c;
    return o;
}
// Two passes, since three pictures at once are more bytes a pixel than WebGL2 (and wgpu) allow.
struct Two { @location(0) a: vec4f, @location(1) b: vec4f }
@fragment fn sown(v: Born) -> Two { return Two(v.a, v.b); }
@fragment fn named(v: Born) -> @location(0) vec4f { return v.c; }
