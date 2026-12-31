// The load lens, in place of what puts the picture together: every surface by how much of what it can bear is asked of the matter behind
// it, and hatched where nobody works that out. t0: colour, t1: shape, t2: what is asked, cell by cell (loads.rs).
const CELLS_EACH: i32 = 8;
const WIDE: i32 = 256;
const TALL: i32 = 64;
const ACROSS: i32 = 8;
// So far from the eye, in tiles, it has been looked at: to the sides, down and up.
const SEEN: vec3f = vec3f(15.0, 2.0, 5.0);
const HATCH: f32 = 5.0;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
fn around(v: i32, n: i32) -> i32 { return ((v % n) + n) % n; }
fn asked_at(p: vec3f) -> vec4f {
    let c = vec3i(floor(p * f32(CELLS_EACH)));
    let z = around(c.z, TALL);
    return textureLoad(t2, vec2i(around(c.x, WIDE), around(c.y, WIDE)) + vec2i(z % ACROSS, z / ACROSS) * WIDE, 0);
}
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let color = textureLoad(t0, px, 0);
    let shape = textureLoad(t1, px, 0);
    let far = far_of(shape);
    if (far <= 0.0) { return vec4f(vec3f(0.004) / g.out_.y, 1.0); }
    let n = normal_of(shape);
    let p = g.eye.xyz + ray(at.xy) * far;
    let off = p - g.eye.xyz;
    let facing = 0.55 + 0.45 * max(dot(n, -normalize(off)), 0.0);
    // Things with grains of their own have been coloured already, grain by grain. Those that have no answer are black.
    if (glow_of(color.a) > 0.97 && any(color.rgb > vec3f(0.0))) { return vec4f(color.rgb * facing / g.out_.y, 1.0); }
    // What it is made of still shows, so that one sees what one looks at.
    let own = 0.55 + 0.9 * min(sqrt(luma(color.rgb)), 0.5);
    let is = asked_at(p - n * 0.03);
    let near = max(abs(off.x), abs(off.y)) < SEEN.x && off.z > -SEEN.y && off.z < SEEN.z;
    if (near && is.a > 0.9) { return vec4f(is.rgb * facing * own / g.out_.y, 1.0); }
    // Lines aslant on every face there is, as wide as they are apart, which run together where they would be finer than a pixel.
    let u = (p.x + p.y + p.z) * HATCH;
    let finest = far * 2.0 * g.right.w / g.size.x * HATCH * 1.4 / max(dot(n, -normalize(off)), 0.05);
    let line = smoothstep(0.22, 0.28, abs(fract(u) - 0.5));
    let shown = mix(line, 0.45, clamp(finest * 1.6 - 0.4, 0.0, 1.0)) * select(0.0, 1.0, near && is.a > 0.4);
    return vec4f(mix(vec3f(0.012, 0.012, 0.015), vec3f(0.11, 0.11, 0.13), shown) * facing * own / g.out_.y, 1.0);
}
