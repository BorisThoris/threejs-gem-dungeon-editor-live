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
    o.color = v.color;
    o.view = -d;
    return o;
}

@fragment fn fs(m: Mid) -> Surface {
    let work = noise(vec2f(m.local.x * 450.0, m.local.z * 28.0));
    let grain = noise(vec2f(m.local.x * 58.0 + m.local.y * 37.0, m.local.z * 54.0));
    let cloth = 0.76 * grain + 0.24 * noise(vec2f(m.local.y * 41.0, m.local.z * 198.0));
    let finish = mix(cloth, work, m.color.a);
    let n = normalize(select(-m.normal, m.normal, dot(m.normal, m.view) >= 0.0));
    let color = to_linear(m.color.rgb * (0.86 + 0.21 * finish));
    let gloss = m.color.a * (0.78 + 0.22 * finish);
    return Surface(vec4f(color * 0.85, pack_alpha(0.0, gloss)), pack_shape(n, m.z));
}
