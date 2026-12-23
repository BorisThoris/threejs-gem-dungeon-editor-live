// Light seen in the air. What the air of a tile takes from light (`takes_in`) is what one sees there: there is no other rule for a
// halo, a shaft or a beam. First into a picture of its own, half as large as the scene: a veil (what the air hides, and the little
// it shows without a lamp), then lamp by lamp. Then laid over the finished scene, with specks where thick air is lit.
// t0: the air, when it is laid; t1: shape
struct In { @location(0) at: vec4f, @location(1) color: vec4f, @location(2) box: vec4f } // as in light.wgsl
struct Mid { @builtin(position) clip: vec4f, @location(0) @interpolate(flat, either) at: vec4f, @location(1) @interpolate(flat, either) color: vec4f }

/// Pixels of the scene to one of the air's, each way.
const COARSE: i32 = 2;
/// Even the cleanest air shows something close to a flame.
const CLEAN: f32 = 0.006;

/// Dark, never blind: however thick the air is, it hides no more than so much of what stands within a few steps, and further off
/// no more than so much. Tiles from the eye where the first ends and the second begins.
const HIDES_NEAR: f32 = 0.5;
const HIDES_FAR: f32 = 0.92;
const STEPS: vec2f = vec2f(4.0, 11.0);

/// What there is at a point: how much it takes on a tile's length, and its colour.
struct Air { rgb: vec3f, thick: f32 }
fn air_at(p: vec3f) -> Air {
    var a = Air(vec3f(0.62, 0.68, 0.8), CLEAN);
    if (g.air.x > 0.0) {
        // In rolls as coarse as everything else, that drift.
        let s = 0.75 * smoke_at(p) * (0.35 + 1.3 * noise(p.xy * 1.3 + vec2f(p.z * 2.0 - g.air.y * 0.16, g.air.y * 0.11)));
        a = Air((a.rgb * a.thick + vec3f(0.26, 0.23, 0.21) * s) / (a.thick + s), a.thick + s);
    }
    if (g.fall.z > 0.0) {
        let m = mist_at(p.z) * (0.25 + 1.5 * noise(p.xy * 0.22 - g.wind.xy * 0.02 * g.wind.w));
        a = Air((a.rgb * a.thick + vec3f(0.8, 0.86, 0.95) * m) / (a.thick + m), a.thick + m);
    }
    return a;
}
/// The way through a pixel of the scene, one long, and how far it goes until something stands there.
fn sees(px: vec2i) -> vec4f {
    let to = ray(vec2f(px) + 0.5);
    let far = far_of(textureLoad(t1, px, 0));
    let long = length(to);
    return vec4f(to / long, select(far, g.fwd.w, far <= 0.0) * long);
}

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }

/// What the air hides on the way out from the eye, in a; and what it shows by the light that is everywhere.
@fragment fn veil(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let half_ = vec2i(at.xy);
    let see = sees(half_ * COARSE + 1);
    let end = min(see.w, select(16.0, 42.0, g.fall.z > 0.0));
    var sum = 0.0; var hue = vec3f(0.0);
    for (var k = 0; k < 6; k++) {
        let a = air_at(g.eye.xyz + see.xyz * end * (f32(k) + bayer(half_)) / 6.0);
        sum += a.thick; hue += a.rgb * a.thick;
    }
    let gone = 1.0 - exp(-sum * end / 6.0);
    let light = g.amb.rgb * 0.5 + mix(g.horizon.rgb, g.fill.rgb, 0.5) * g.sun.w;
    return vec4f(hue / sum * light * gone / g.out_.y, gone);
}

@vertex fn vs_lamp(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    o.clip = vec4f(mix(v.box.xy, v.box.zw, corner(i)), 0.0, 1.0);
    o.at = v.at; o.color = v.color;
    return o;
}
/// One lamp. Each pixel looks at one point of its way out, sooner one near the lamp, and asks what light gets there; sixteen
/// neighbours look at sixteen, and `lay` evens them out.
@fragment fn lamp(m: Mid) -> @location(0) vec4f {
    let half_ = vec2i(m.clip.xy);
    let see = sees(half_ * COARSE + 1);
    let to = m.at.xyz - g.eye.xyz;
    let near = dot(to, see.xyz);
    let off2 = max(dot(to, to) - near * near, 0.0);
    let r2 = m.at.w * m.at.w;
    if (off2 >= r2) { discard; }
    let half_way = sqrt(r2 - off2);
    let from_ = max(near - half_way, 0.05); let until = min(near + half_way, see.w);
    if (until <= from_) { discard; }
    // As wide as the flame itself, no light comes nearer to a point.
    let off = sqrt(off2 + 0.02);
    let a0 = atan((from_ - near) / off); let a1 = atan((until - near) / off);
    let s = near + off * tan(mix(a0, a1, bayer(half_)));
    let p = g.eye.xyz + see.xyz * s;
    let d2 = dot(m.at.xyz - p, m.at.xyz - p);
    let k = min(d2 / r2, 1.0);
    let air = air_at(p);
    let got = passes(p, m.at.xyz, most_of(m.color.a));
    if (got.x <= 0.0) { discard; }
    // Ends at nothing where the lamp's light does: there is no edge.
    let fades = (1.0 - k) * (1.0 - k) / (1.0 + 2.5 * k);
    // The lamp in the hand throws its light ahead.
    let thrown = select(1.0, 0.06 + g.hand_color[0].a * beam(see.xyz) * beam(see.xyz), m.color.a < 0.0);
    var back = exp(-got.y - air.thick * s * 0.5);
    // By day an eye sees little of a lamp: compose.wgsl.
    if (g.sun.w > 0.5) { back *= 1.0 - 0.9 * min(luma(g.fill.rgb) * 1.6, 1.0); }
    let much = air.thick * (a1 - a0) / off * fades * thrown * back * got.x * 0.28;
    return vec4f(m.color.rgb * air.rgb * much / g.out_.y, 0.0);
}

/// Over the scene, one pixel to a pixel: what the sixteen next to it saw that look as far as it does, in steps.
@fragment fn lay(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = vec2i(at.xy);
    let most = vec2i(textureDimensions(t0)) - 1;
    let far = far_of(textureLoad(t1, px, 0));
    let own = select(far, g.fwd.w, far <= 0.0);
    let first = (px - 1) / COARSE - 1;
    var sum = vec4f(0.0); var all = 0.0;
    for (var k = 0; k < 16; k++) {
        let q = clamp(first + vec2i(k & 3, k >> 2u), vec2i(0), most);
        let f = far_of(textureLoad(t1, q * COARSE + 1, 0));
        let there = select(f, g.fwd.w, f <= 0.0);
        let w = 0.002 + exp(-abs(there - own) / (0.08 + own * 0.06));
        sum += textureLoad(t0, q, 0) * w; all += w;
    }
    var c = sum / all;
    let m = max(c.r, max(c.g, c.b)) * g.out_.y;
    if (m > 0.00005) {
        // Steps as on the screen: even to the eye, so finer where it is dark.
        let v = pow(m, 0.45) * 26.0;
        let q = floor(v + bayer(px)) / 26.0;
        c = vec4f(c.rgb * pow(q, 2.2222) / m, c.a);
    }
    // Asked here and not in the small picture, so that it goes by how far this very pixel looks.
    let most_hid = mix(HIDES_NEAR, HIDES_FAR, smoothstep(STEPS.x, STEPS.y, own));
    return vec4f(c.rgb, min(floor(c.a * 24.0 + bayer(px)) / 24.0, most_hid));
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
    // One pixel, on the picture's own grid.
    let px = (floor((mid * 0.5 + 0.5) * g.size.xy) + corner(i)) / g.size.xy * 2.0 - 1.0;
    o.clip = select(vec4f(2.0, 2.0, 0.0, 1.0), vec4f(px.x, -px.y, 0.0, 1.0), at.w > 0.3);
    o.p = p; o.z = at.w; o.one = fract(seed.x * 57.0 + seed.y * 13.0);
    return o;
}
@fragment fn speck(m: Speck) -> @location(0) vec4f {
    let px = vec2i(m.clip.xy);
    let far = far_of(textureLoad(t1, px, 0));
    if (far > 0.0 && m.z > far) { discard; }
    let thick = air_at(m.p).thick;
    if (m.one > thick * 6.0) { discard; }
    let c = textureLoad(t0, min(px / COARSE, vec2i(textureDimensions(t0)) - 1), 0).rgb;
    return vec4f(c * (2.2 + 2.0 * m.one), 0.0);
}
