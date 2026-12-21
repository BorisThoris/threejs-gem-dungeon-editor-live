// The interface: textured quads in its own pixels, in the order they were given.
struct In { @location(0) at: vec4f, @location(1) src: vec4f, @location(2) color: vec4f, @location(3) tex: vec4u }
struct Mid { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat, either) color: vec4f, @location(2) @interpolate(flat, either) tex: u32 }
@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    let c = corner(i);
    let p = (v.at.xy + c * v.at.zw) * g.scr.w / g.size.xy;
    var o: Mid;
    o.clip = vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.uv = v.src.xy + c * v.src.zw; o.color = v.color; o.tex = v.tex.x;
    return o;
}
@fragment fn fs(m: Mid) -> @location(0) vec4f {
    let uv = vec2i(floor(m.uv));
    var c: vec4f;
    if (m.tex == 0u) { c = textureLoad(ui_sheet, uv, 0); }
    else if (m.tex == 1u) { c = textureLoad(atlas_color, uv, 0); c = vec4f(to_srgb(c.rgb), c.a); }
    else { c = textureLoad(ui_map, uv, 0); }
    c *= m.color;
    return c;
}
