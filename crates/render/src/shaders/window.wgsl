// The finished picture, a whole number of window pixels to each of its own. t0: picture
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let px = min(vec2i(at.xy / g.scr.z), vec2i(g.size.xy) - 1);
    let c = textureLoad(t0, px, 0).rgb;
    return vec4f(select(c, to_linear(c), g.out_.x > 0.5), 1.0);
}
