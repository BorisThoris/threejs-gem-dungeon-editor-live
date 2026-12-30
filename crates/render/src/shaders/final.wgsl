// Bloom, grade, and what the player's own eyes do. Still one pixel to a pixel, encoded for the eye; the interface goes on top. t0: scene, t1, t2: bloom, near and wide
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
/// Four overlapping looks at a small picture hide its pixels.
fn wide(uv: vec2f) -> vec3f {
    let d = 0.75 / vec2f(textureDimensions(t2));
    return (textureSampleLevel(t2, smooth_, uv + d, 0.0).rgb + textureSampleLevel(t2, smooth_, uv - d, 0.0).rgb
        + textureSampleLevel(t2, smooth_, uv + vec2f(d.x, -d.y), 0.0).rgb + textureSampleLevel(t2, smooth_, uv + vec2f(-d.x, d.y), 0.0).rgb) * 0.25;
}
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let v = at.xy;
    let px = vec2i(at.xy);
    let any = g.gaze[0].z > 0.5; let on = pane_dot(v);
    var c = vec3f(0.0);
    if (any) { c = through(v, on); } else { c = textureLoad(t0, px / i32(g.fine.z), 0).rgb; }
    c += textureSampleLevel(t1, smooth_, v / g.fine.xy, 0.0).rgb * 0.35 + wide(v / g.fine.xy) * 0.5;
    c *= g.out_.y * g.high.a;
    let s = at.xy / g.fine.xy * 2.0 - 1.0;
    let far = dot(s * vec2f(0.86, 0.8), s * vec2f(0.86, 0.8));
    c *= 1.0 - clamp(0.32 * far * far, 0.0, 1.0);
    // Gloom closes in like water; a wound shows red at the rim and never hides the middle.
    // What is dark already it leaves as it is: nobody is ever blind.
    let under = smoothstep(0.0, 0.05, luma(c));
    c *= mix(1.0, mix(0.85, max(smoothstep(0.8, 0.1, far) * 0.8, 0.12), under), g.post.y);
    let grey = luma(c);
    let t = smoothstep(0.0, 0.45, grey);
    c = mix(vec3f(grey), c, g.low.a) * mix(g.low.rgb, g.high.rgb, t);
    c += vec3f(0.42, 0.012, 0.008) * g.post.x * smoothstep(0.1, 1.5, far);
    c += vec3f(1.0, 0.86, 0.6) * g.post.z + vec3f(0.05, 0.038, 0.012) * g.post.w;
    if (any) { c = smeared(c, on); }
    if (g.gaze[0].x > 0.0) { c = lidded(c, on); }
    // A gentle shoulder, and a toe that keeps black black.
    // What is bright and strongly coloured gets it by its strongest part, or a fire goes yellow and then white. Lamplit stone is
    // neither, and keeps its shine.
    let top = max(c.r, max(c.g, c.b));
    let kept = c * ((1.0 + top * 0.12) / (1.0 + top * 0.62));
    c = mix(c * (1.0 + c * 0.12) / (1.0 + c * 0.62), kept, smoothstep(0.5, 1.6, top) * (1.0 - smoothstep(0.15, 0.4, min(c.r, min(c.g, c.b)) / max(top, 0.001))));
    c = rolled(c, 0.8, 0.19);
    var o = to_srgb(c);
    o += (bayer(px) - 0.5) / 255.0;
    return vec4f(o, 1.0);
}
