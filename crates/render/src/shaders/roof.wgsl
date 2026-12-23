// What `compose.wgsl` asks of the world, on a floor that has a roof. The same for the land is `above.wgsl`: so nobody waits for a sky
// to be compiled who has not come out under it.
const ABOVE: bool = false;
fn enter(p: vec3f, n: vec3f) {}
fn mirrored_in() {}
fn lamplight(l: vec3f) -> vec3f { return l; }
/// How much dust there is for a beam to hang in.
fn dust() -> f32 { return 1.0; }
/// The light there is without a lamp, and how much of a lamp's one sees by it.
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> vec4f { return vec4f(faint, 1.0); }
/// What there is in a direction where the picture has nothing.
fn open_air(p: vec3f, way: vec3f, bare: bool, dots: f32) -> vec3f { return g.amb.rgb * 0.12; }
fn sun_on(p: vec3f, back: vec3f) -> vec3f { return vec3f(0.0); }
/// The air itself takes a little of everything with distance.
fn distance_on(c: vec3f, p: vec3f, away: f32) -> vec3f { return mix(c, g.amb.rgb * 0.05, 1.0 - exp(-away * 0.018)); }
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return c; }
