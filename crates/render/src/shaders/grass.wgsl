// Grass, blade by blade: twelve corners each, that bend with the wind, with whoever walks through them and under snow. What
// carries a head (a flower, a reed) is a second instance in the same place, a strip at the tip, or two across each other.
struct In {
    @location(0) at: vec4f,   // where it stands; how high it is
    @location(1) look: vec4f, // colour of a head, or how light and how dry a blade is; what sort it is, in 255ths
    @location(2) how: vec4f,  // which way it leans, of itself; which share of them is thinner than it; how wide, of a sixth of a unit
}
struct Mid { @builtin(position) clip: vec4f, @location(0) color: vec4f /* a: how damp its ground is */, @location(1) shape: vec4f, @location(2) up: f32, @location(3) petal: vec3f /* across a flower and up it, -1 to 1; how many dots of the picture it is wide, 0 for what is none */, @location(4) at: vec2f }
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }

/// How many of them are drawn so far off, of all there are. `grass.rs` says the same.
fn thick(away: f32) -> f32 { return clamp(1.12 - away * 0.075, 0.1, 1.0) * (1.0 - smoothstep(24.0, 30.0, away)); }

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    o.clip = vec4f(0.0, 0.0, 0.0, 1.0);
    let sort = u32(v.look.a * 255.0 + 0.5);
    let head = sort >= 3u && sort < 5u;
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
    // Small eddies ride on the gusts of `blows_at` and go by with them, so that in still air nothing stirs. The wind has come so far
    // as `wind.w` says, which begins again after ten turns: only tenths of one fit. What is long and thin shakes most.
    let to = g.wind.xy / max(g.wind.z, 0.01);
    let shiver = sin((dot(foot.xy, to) * 0.35 - g.wind.w) * 5.3 + (foot.y * to.x - foot.x * to.y) * 2.9) * 0.05 * min(g.wind.z, 4.0) * min(high / max(v.how.w * 2.0, 0.05), 1.0);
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
        // Four petals about a heart are two strips across each other. What a reed carries is one.
        if (sort == 4u && i > 5u) { return o; }
        var k = corner(i % 6u) - 0.5;
        if (sort == 3u) { if (i < 6u) { k.x *= 0.45; } else { k.y *= 0.45; } }
        let open = select(1.0, mix(0.5, 1.0, g.soak.w), sort == 3u);
        // A head is as wide as it says, a quarter of a unit at most; from afar fewer of them stand for all, each a little bigger.
        // Before one's nose it is no board.
        let s = max(v.how.w * 0.25 / pow(some, 0.3) * open * clamp(dot(d0, g.fwd.xyz) * 0.55, 0.15, 1.0), pixel * 1.05);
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
        // The colours of the ground it stands on, so that a meadow goes on where its blades end.
        let k = v.look.r * 0.85 + 0.15;
        let b = blight_at(foot.xy);
        c = faded(sward(v.look.b, k, b), foot.xy, v.look.g, k, b);
        if (sort == 1u) { c = faded(mix(tint(WOOD_DARK, b), tint(WOOD_LIGHT, b), k).rgb, foot.xy, v.look.g, k, b); }
        if (sort == 2u) { c = faded(mix(tint(MARSH_DARK, b), tint(MARSH_LIGHT, b), k).rgb, foot.xy, v.look.g, k, b); }
        c *= mix(1.0, gleam(foot.xy), select(1.0, 0.5, sort == 1u));
        if (sort == 5u) { c = vec3f(0.022, 0.019, 0.018); }
    }
    o.color = vec4f(c, select(v.look.b, 0.5, head));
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
    // Near by a flower has a heart, and its own shade below; from afar it is a dot.
    if (m.petal.z > 2.5) {
        let q = abs(m.petal.xy);
        c *= select(1.0, 0.62, m.petal.y > 0.3);
        let pale = min(m.color.r, min(m.color.g, m.color.b)) > 0.3;
        if (m.petal.z > 4.0 && max(q.x, q.y) < 0.34) { c = select(m.color.rgb * 0.16, vec3f(0.78, 0.46, 0.05), pale); }
    }
    // What lies in its own cell, no dearer than one look: snow, wet, and what the ground has kept of fire, frost and damp (`left_here` in pools.rs).
    let here = flakes(vec2i(floor((m.at + 0.002) * CELLS))); let kept = u32(here.w * 255.0 + 0.5);
    let wet = max(max(g.soak.x, here.y), f32((kept >> 5u) & 3u) / 3.0);
    c *= 1.0 - 0.3 * wet;
    // Fire that went by has singed it, the tips most.
    c = mix(c, vec3f(0.035, 0.024, 0.016), f32(kept & 7u) / 7.0 * mix(0.5, 0.95, m.up));
    // Snow, and before it rime, which begins at the tips and wants damp; on warm ground there is neither.
    let cold = 1.0 - hearth(m.at);
    c = mix(c, vec3f(0.72, 0.78, 0.88), (0.08 + 0.72 * step(0.78, m.up)) * smoothstep(0.0, 0.35, here.x));
    let rime = max(g.soak.z * cold * mix(0.35, 0.8, max(m.color.a, max(wet, g.fall.z))), f32((kept >> 3u) & 3u) / 3.0 * 0.6);
    c = mix(c, vec3f(0.60, 0.70, 0.80), smoothstep(0.15, 0.95, m.up) * rime);
    return Surface(vec4f(c, pack_alpha(0.0, 0.0)), pack_shape(normalize(m.shape.xyz), m.shape.w));
}
