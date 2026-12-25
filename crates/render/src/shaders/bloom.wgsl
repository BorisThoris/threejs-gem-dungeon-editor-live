// Hot pixels bleed. A small halo and a wide one, a quarter and a sixteenth of the size. t0: source
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
fn tap(uv: vec2f) -> vec4f { return textureSampleLevel(t0, smooth_, uv, 0.0); }
/// All that lies under a pixel four of the game's wide, however fine the scene is: each look takes in two by two.
fn box4(at: vec4f) -> vec4f {
    let px = 1.0 / vec2f(textureDimensions(t0));
    let wide = 4.0 * g.clouds.w;
    let n = max(i32(ceil(wide * 0.5)), 2);
    let uv = at.xy * wide * px;
    var c = vec4f(0.0);
    for (var k = 0; k < n * n; k++) { c += tap(uv + (vec2f(f32(k % n), f32(k / n)) + 0.5 - f32(n) * 0.5) * (wide / f32(n)) * px); }
    return c / f32(n * n);
}
@fragment fn pick(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = sound(box4(at));
    let m = max(c.r, max(c.g, c.b)) * g.out_.y;
    // Lamplit stone is not hot: if it bled, a whole wall would lie as haze over whoever stands before it. By day nothing bleeds but the
    // sun and what glints: a bright sky would lay a veil over everything.
    let bar = max(1.5, g.sun.w * (0.6 + 3.0 * min(luma(g.fill.rgb) * 2.0, 1.0)));
    // How much of it may bleed at all is in the alpha: see `bleeds` in compose.wgsl.
    return vec4f(c.rgb * max(m - bar, 0.0) / (m + 0.35) * min(c.a, 1.0), 1.0);
}
@fragment fn down(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = 1.0 / vec2f(textureDimensions(t0));
    let uv = at.xy * 4.0 * px;
    var c = tap(uv).rgb * 0.2;
    for (var k = 0; k < 4; k++) {
        let d = vec2f(f32(k & 1), f32(k >> 1u)) * 2.0 - vec2f(1.0);
        c += (tap(uv + d * px * 1.5) * 0.12 + tap(uv + d.yx * vec2f(1.0, -1.0) * px * 4.0) * 0.08).rgb;
    }
    return vec4f(c, 1.0);
}
