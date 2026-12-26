// Another place, seen through a hole in this one: a picture of it as large as this, of which the hole shows what it covers. See beyond.rs.
@vertex fn vs(@builtin(vertex_index) i: u32, @location(0) hole: vec4f, @location(1) high: f32) -> @builtin(position) vec4f { return place(vec3f(hole.xy + corner(i) * hole.zw, high)); }
// Where the other place is drawn at all: as far away as anything can be. A corner behind the eyes stays behind them.
@vertex fn vs_opens(@builtin(vertex_index) i: u32, @location(0) hole: vec4f, @location(1) high: f32) -> @builtin(position) vec4f { let p = place(vec3f(hole.xy + corner(i) * hole.zw, high)); return vec4f(p.xy, p.w, p.w); }
struct Shapes { @location(0) color: vec4f, @location(1) shape: vec4f }
@fragment fn opens() -> Shapes { return Shapes(vec4f(0.0), vec4f(0.0)); }
@fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f { return textureLoad(t0, vec2i(at.xy), 0); }
