// Grass, blade by blade: twelve corners each, that bend with the wind, with whoever walks through them and under snow. What
// carries a head (a flower, a reed) is a second instance in the same place, whose first six corners are a square at the tip.
struct In {
    @location(0) at: vec4f,   // where it stands; how high it is
    @location(1) look: vec4f, // colour of a head, or how light and how dry a blade is; what sort it is, in 255ths
    @location(2) how: vec4f,  // which way it leans, of itself; which share of them is thinner than it; how wide, of a sixth of a unit
}
struct Mid { @builtin(position) clip: vec4f, @location(0) color: vec4f, @location(1) shape: vec4f, @location(2) up: f32, @location(3) petal: vec3f /* across a flower and up it, -1 to 1; how many dots of the picture it is wide, 0 for what is none */, @location(4) at: vec2f }
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }

/// How many of them are drawn so far off, of all there are. `grass.rs` says the same.
fn thick(away: f32) -> f32 { return clamp(1.12 - away * 0.075, 0.1, 1.0) * (1.0 - smoothstep(24.0, 30.0, away)); }

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    o.clip = vec4f(0.0, 0.0, 0.0, 1.0);
    let sort = u32(v.look.a * 255.0 + 0.5);
    let head = sort >= 3u && sort < 5u;
    if (head && i > 5u) { return o; }
    let foot = v.at.xyz;
    let d0 = foot - g.eye.xyz;
    let away = length(d0);
    let some = thick(away);
    let stays = clamp((some - v.how.z) * 9.0, 0.0, 1.0);
    if (stays <= 0.0 || dot(d0, g.fwd.xyz) < -0.6) { return o; }
    let high = v.at.w * stays * (1.0 - 0.6 * g.fall.w * (1.0 - hearth(foot.xy)));
    // How it hangs: of itself, with the wind, and away from whoever is in it.
    var lean = (v.how.xy * 2.0 - 1.0) * select(0.35, 0.95, sort == 1u);
    let blow = blows_at(foot.xy);
    let shiver = sin(g.eye.w * (5.0 + 3.0 * v.how.z) + (foot.x * 7.0 + foot.y * 11.0)) * 0.035 * min(g.wind.z, 4.0);
    lean += blow * (0.10 + shiver) + vec2f(-blow.y, blow.x) * shiver * 0.5;
    var down = 0.0;
    let off = foot.xy - g.eye.xy;
    let near = 1.0 - smoothstep(0.2, 0.75, length(off));
    lean += off / max(length(off), 0.05) * near * 0.9;
    down = near * 0.45;
    for (var k = 0; k < 8; k++) {
        let b = g.movers[k];
        if (b.z <= 0.0) { break; }
        let c = foot.xy - b.xy;
        let l = length(c);
        let in_ = 1.0 - smoothstep(b.z * 0.6, b.z + 0.3, l);
        lean += c / max(l, 0.05) * in_ * 0.8;
        down = max(down, in_ * 0.5);
    }
    let strong = length(lean);
    lean *= min(1.0, 1.15 / max(strong, 0.001));
    let tall = high * (1.0 - down) / sqrt(1.0 + dot(lean, lean) * 0.6);
    let z0 = max(dot(d0, g.fwd.xyz), 0.05);
    let pixel = 2.0 * g.right.w * z0 / g.size.x;
    let wide = max(v.how.w * 0.16 / sqrt(some), pixel * 1.05);
    var p: vec3f;
    var up = 1.0;
    var petal = vec3f(0.0);
    if (head) {
        p = foot + vec3f(lean * high * 0.6, tall);
        let k = corner(i) - 0.5;
        let open = select(1.0, mix(0.5, 1.0, g.soak.w), sort == 3u);
        // A head is as wide as it says, a quarter of a unit at most; from afar fewer of them stand for all, each a little bigger.
        let s = max(v.how.w * 0.25 / pow(some, 0.3) * open, pixel * 1.05);
        p += g.right.xyz * k.x * s - g.up.xyz * k.y * s * select(1.0, 3.2, sort == 4u);
        if (sort == 3u) { petal = vec3f(k * 2.0, s / pixel); }
    } else {
        let part = i / 6u;
        let q = corner(i % 6u);
        up = (f32(part) + (1.0 - q.y)) * 0.5;
        let across = normalize(vec2f(-d0.y, d0.x) + vec2f(1e-4, 0.0));
        // A frond is widest in the middle.
        let shape = select(1.0 - 0.8 * up, 0.35 + 1.1 * up * (1.0 - up) * 2.0, sort == 1u);
        p = foot + vec3f(lean * high * up * up * 0.6, tall * up) + vec3f(across, 0.0) * (q.x - 0.5) * max(wide * shape, pixel * 0.9);
    }
    o.clip = place(p);
    let z = dot(p - g.eye.xyz, g.fwd.xyz);
    let n = normalize(vec3f(-lean * 0.35, 1.0) - g.fwd.xyz * vec3f(0.35, 0.35, 0.0));
    var c = to_linear(v.look.rgb);
    if (!head) {
        // The colours of the ground it stands on (`earth` in land.wgsl), so that a meadow goes on where its blades end. A 0 stands on deep soil.
        let k = v.look.r * 0.85 + 0.15;
        let b = blight_at(foot.xy);
        // As the ground under it, and deeper and bluer where that is damp.
        c = mix(meadow(foot.xy, noise(foot.xy * 0.17 + 5.0) - select(0.0, DEEP, v.look.g == 0.0), v.look.g, k, b), faded(mix(tint(LUSH_DARK, b), tint(LUSH_LIGHT, b), k).rgb, foot.xy, v.look.g, k, b), smoothstep(0.5, 0.9, v.look.b) * 0.8);
        if (sort == 1u) { c = faded(mix(tint(WOOD_DARK, b), tint(WOOD_LIGHT, b), k).rgb, foot.xy, v.look.g, k, b); }
        if (sort == 2u) { c = faded(mix(tint(MARSH_DARK, b), tint(MARSH_LIGHT, b), k).rgb, foot.xy, v.look.g, k, b); }
        c *= mix(1.0, gleam(foot.xy), select(1.0, 0.5, sort == 1u));
        if (sort == 5u) { c = vec3f(0.022, 0.019, 0.018); }
    }
    c *= 1.0 - 0.3 * g.soak.x;
    o.color = vec4f(c, 0.0);
    o.shape = vec4f(n, z);
    o.up = up;
    o.at = foot.xy;
    o.petal = petal;
    return o;
}
@fragment fn fs(m: Mid) -> Surface {
    // Dark at the foot, in steps.
    let k = floor(clamp(m.up, 0.0, 0.999) * 4.0) / 3.0;
    var c = m.color.rgb * mix(0.38, 1.1, k);
    // Near by a flower has no corners, a heart, and its own shade below; from afar it is a dot.
    if (m.petal.z > 2.5) {
        let q = abs(m.petal.xy);
        if (q.x + q.y > 1.45) { discard; }
        c *= select(1.0, 0.62, m.petal.y > 0.3);
        let pale = min(m.color.r, min(m.color.g, m.color.b)) > 0.3;
        if (m.petal.z > 4.0 && max(q.x, q.y) < 0.34) { c = select(m.color.rgb * 0.16, vec3f(0.78, 0.46, 0.05), pale); }
    }
    // Snow, and before it rime, which begins at the tips; on warm ground there is neither.
    let cold = 1.0 - hearth(m.at);
    c = mix(c, vec3f(0.72, 0.78, 0.88), (0.08 + 0.72 * step(0.78, m.up)) * smoothstep(0.0, 0.35, snow_in(m.at).x));
    c = mix(c, vec3f(0.60, 0.70, 0.80), smoothstep(0.15, 0.95, m.up) * g.soak.z * 0.6 * cold);
    return Surface(vec4f(c, pack_alpha(0.0, 0.0)), pack_shape(normalize(m.shape.xyz), m.shape.w));
}
