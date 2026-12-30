// Close weapons and hands share depth, material normals and lights with the figure holding it.
struct In {
    @location(0) at: vec3f,
    @location(1) normal: vec3f,
    @location(2) local: vec3f,
    @location(3) color: vec4f,
    @location(4) depth: f32,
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

@vertex fn vs(v: In) -> Mid {
    let d = v.at - g.eye.xyz;
    let z = dot(d, g.fwd.xyz);
    var o: Mid;
    let scale = g.fwd.w / (g.fwd.w - g.size.z);
    let depth = (z - g.size.z) * scale * v.depth;
    o.clip = vec4f(dot(d, g.right.xyz) / g.right.w, dot(d, g.up.xyz) / g.up.w, depth, z);
    o.normal = v.normal;
    o.z = z;
    o.local = v.local;
    o.lies = floor(v.color.a * 0.5);
    o.color = vec4f(v.color.rgb, v.color.a - o.lies * 2.0);
    o.view = -d;
    return o;
}

/// `Lies` in `gem_matter::looks`: how a stuff is made within a grain. The bank says which, and `own.rs` puts it before the gloss.
const THREADS: f32 = 1.0;
const FIBRES: f32 = 2.0;
const DRAWN: f32 = 3.0;
const CREASED: f32 = 4.0;
/// So many threads, rings, layers and creases go to a unit of the mesh's own space, and so much darker is the seam between two of them.
const FINE: vec4f = vec4f(46.0, 210.0, 330.0, 34.0);
const DEEP: vec4f = vec4f(0.24, 0.26, 0.055, 0.22);
/// Where the heart of the tree was that a haft was split from, across it, and how much it leans from there to a unit along.
const HEART: vec2f = vec2f(0.031, -0.047);
const LEANS: vec2f = vec2f(0.021, 0.013);
/// By how many rings or layers one lies higher where the grains about it are as light as can be.
const HEAVES: f32 = 7.0;

/// How high a thread is over the seams at its two sides, 0 to 1.
fn back_of(x: f32) -> f32 { return 1.0 - 4.0 * (x - round(x)) * (x - round(x)); }
/// What is finer than two pixels is not seen by itself, but as what it comes to.
fn told(high: f32, mean: f32, wide: f32) -> f32 { return mix(high, mean, smoothstep(0.25, 0.6, wide)); }

@fragment fn fs(m: Mid) -> Surface {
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
    let crease = vec2f(q.x + 0.55 * q.y, q.y - 0.7 * q.x) * FINE.w + heave;
    let thread = q * FINE.x;
    let wide = vec4f(max(fwidth(thread.x), fwidth(thread.y)), fwidth(ring), fwidth(layer), max(fwidth(crease.x), fwidth(crease.y)));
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
        high = told(sqrt(min(back_of(crease.x), back_of(crease.y))), 0.7, wide.w); deep = DEEP.w;
    }
    let seam = 1.0 - deep * (1.0 - high);
    let n = normalize(select(-m.normal, m.normal, dot(m.normal, m.view) >= 0.0));
    let color = to_linear(m.color.rgb * seam);
    return Surface(vec4f(color * 0.85, pack_alpha(0.0, shine * seam)), pack_shape(n, m.z));
}
