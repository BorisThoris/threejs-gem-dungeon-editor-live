// What the player holds, over everything, a scene pixel to an art pixel, lit by whatever light falls on the player.
struct In { @location(0) at: vec4f, @location(1) rect: vec4u, @location(2) extra: vec4f } // x, y, w, h in scene pixels; atlas; nothing, flash, glow gain / 2
struct Mid { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat, either) rect: vec4u, @location(2) @interpolate(flat, either) extra: vec4f }
@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    let c = corner(i);
    let p = (v.at.xy + c * v.at.zw) / g.size.xy;
    var o: Mid;
    o.clip = vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.uv = c * vec2f(v.rect.zw); o.rect = v.rect; o.extra = v.extra;
    return o;
}
@fragment fn fs(m: Mid) -> @location(0) vec4f {
    let uv = vec2i(m.rect.xy) + clamp(vec2i(floor(m.uv)), vec2i(0), vec2i(m.rect.zw) - 1);
    let c = textureLoad(atlas_color, uv, 0);
    if (c.a < 0.5) { discard; }
    let aux = textureLoad(atlas_aux, uv, 0);
    var n = vec3f(aux.rg * 2.0 - 1.0, 0.0);
    n.z = sqrt(max(1.0 - dot(n.xy, n.xy), 0.0));
    var l = g.amb.rgb * 0.8;
    for (var k = 0; k < 2; k++) {
        let to = g.hand_dir[k].xyz;
        let half_ = normalize(to + vec3f(0.0, 0.0, 1.0));
        l += g.hand_color[k].rgb * (max((dot(n, to) + 0.3) / 1.3, 0.0) + pow(max(dot(n, half_), 0.0), 24.0) * 0.5);
    }
    // Out of doors the day is on it too, from over the shoulder.
    if (g.sun.w > 0.5) { l += (mix(g.fair[BOUNCE].rgb, g.fair[SHADE].rgb, clamp(0.5 + 0.5 * n.y, 0.0, 1.0)) + g.sunlight.rgb * max(dot(n, vec3f(0.48, 0.64, 0.6)), 0.0) * 0.6) * g.air.z; }
    let lit = c.rgb * band(l, bayer(vec2i(floor(m.uv)))) + c.rgb * aux.a * m.extra.z * 5.0 + vec3f(m.extra.y);
    return vec4f(lit / g.out_.y, 1.0);
}
