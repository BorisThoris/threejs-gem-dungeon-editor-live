// One picture laid over another, pixel for pixel: how the old one is kept, and how the poured one is put back. t0: from
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return full(i); }
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f { return vec4f(textureLoad(t0, vec2i(at.xy), 0).rgb, 1.0); }
