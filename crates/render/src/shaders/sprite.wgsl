// Everything that is a picture: upright and turned to the eye, hung on a wall, or laid on the ground. Each pixel carries
// its own depth, so a sprite sinks into a wall or another body as a solid thing does.
struct In {
    @location(0) pos: vec3f, // the anchor
    @location(1) turn: vec2f, // the way it faces; size. A turn past 50 lies on the ground, its top to the north when 100.
    @location(2) rect: vec4u, @location(3) anchor: vec2i,
    @location(4) tint: vec4f,  // rgb multiplies; a: how much of it shows (dissolves in a dither)
    @location(5) extra: vec4f, // flash to white; gloss; hidden above this height: (h + 1) / 10; glow gain / 2
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) uv: vec2f,
    @location(2) @interpolate(flat, either) rect: vec4u, @location(3) @interpolate(flat, either) turn: vec2f,
    @location(4) @interpolate(flat, either) tint: vec4f, @location(5) @interpolate(flat, either) extra: vec4f,
}
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f, @builtin(frag_depth) depth: f32 }
struct Frame { side: vec3f, top: vec3f, out_: vec3f }

fn frame_of(turn: f32) -> Frame {
    var f: Frame;
    if (turn > 50.0) {
        let a = turn - 100.0;
        f.side = vec3f(cos(a), sin(a), 0.0); f.top = vec3f(sin(a), -cos(a), 0.0); f.out_ = vec3f(0.0, 0.0, 1.0);
    } else {
        f.out_ = vec3f(cos(turn), sin(turn), 0.0); f.side = vec3f(f.out_.y, -f.out_.x, 0.0); f.top = vec3f(0.0, 0.0, 1.0);
    }
    return f;
}
@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    let f = frame_of(v.turn.x);
    let c = corner(i) * vec2f(v.rect.zw);
    let q = (c - vec2f(v.anchor)) * v.turn.y / PPU;
    var o: Mid;
    o.at = v.pos + f.side * q.x - f.top * q.y;
    o.clip = place(o.at);
    o.uv = c; o.rect = v.rect; o.turn = v.turn; o.tint = v.tint; o.extra = v.extra;
    return o;
}
fn texel(m: Mid, uv: vec2f) -> vec2i { return vec2i(m.rect.xy) + clamp(vec2i(floor(uv)), vec2i(0), vec2i(m.rect.zw) - 1); }

@fragment fn fs(m: Mid) -> Surface {
    let step_ = fwidth(m.uv);
    let uv = texel(m, m.uv);
    var c = textureLoad(atlas_color, uv, 0);
    let aux = textureLoad(atlas_aux, uv, 0);
    if (max(step_.x, step_.y) > 1.25) {
        // Further off than its own pixels: average four, so nothing sparkles as it walks away.
        let s = step_ * 0.25;
        let a0 = textureLoad(atlas_color, texel(m, m.uv + vec2f(-s.x, -s.y)), 0); let a1 = textureLoad(atlas_color, texel(m, m.uv + vec2f(s.x, -s.y)), 0);
        let a2 = textureLoad(atlas_color, texel(m, m.uv + vec2f(-s.x, s.y)), 0); let a3 = textureLoad(atlas_color, texel(m, m.uv + vec2f(s.x, s.y)), 0);
        let a = a0.a + a1.a + a2.a + a3.a;
        c = vec4f((a0.rgb * a0.a + a1.rgb * a1.a + a2.rgb * a2.a + a3.rgb * a3.a) / max(a, 0.01), a * 0.25);
    }
    if (c.a < 0.45 || m.tint.a <= bayer(vec2i(m.clip.xy)) || m.at.z > m.extra.z * 10.0 - 1.0) { discard; }
    let f = frame_of(m.turn.x);
    let n2 = aux.rg * 2.0 - 1.0;
    let n = normalize(f.side * n2.x + f.top * n2.y + f.out_ * sqrt(max(1.0 - dot(n2, n2), 0.0)));
    let z = dot(m.at + f.out_ * (round(aux.b * 255.0) - 128.0) / 32.0 * m.turn.y - g.eye.xyz, g.fwd.xyz);
    if (z < g.size.z) { discard; }
    var o: Surface;
    o.color = vec4f(mix(c.rgb * m.tint.rgb, vec3f(1.0), m.extra.x), pack_alpha(max(aux.a * m.extra.w * 2.0, m.extra.x * 0.12), m.extra.y));
    o.shape = pack_shape(n, z);
    o.depth = depth_of(z);
    return o;
}
