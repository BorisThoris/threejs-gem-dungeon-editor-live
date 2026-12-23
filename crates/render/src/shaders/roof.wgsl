// What `compose.wgsl` asks of the world on a floor that has a roof. The same for the land is `above.wgsl`, which is far longer: whoever
// has not come out under the sky does not wait for it.
const ABOVE: bool = false;
/// What there is to find out once about the place in a pixel, and that what comes next is only mirrored there.
fn enter(p: vec3f, n: vec3f) {}
fn mirrored_in() {}
/// What a lamp's light comes to, and how much dust there is for its beam to hang in.
fn lamplight(l: vec3f) -> vec3f { return l; }
fn dust() -> f32 { return 1.0; }
/// The light there is without a lamp; how much of a lamp's one sees by it.
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> vec4f { return vec4f(faint, 1.0); }
/// What there is on a way where the picture has nothing.
fn open_air(p: vec3f, way: vec3f, bare: bool, dots: f32) -> vec3f { return g.amb.rgb * 0.12; }
/// How much of the sky is over a point.
fn overhead(p: vec3f) -> f32 { return 0.0; }
/// The sun itself, in water.
fn sun_in(way: vec3f) -> vec3f { return vec3f(0.0); }
/// The air itself takes a little of everything with distance.
fn far_off(c: vec3f, away: f32, sky: f32) -> vec3f { return mix(c, g.amb.rgb * 0.05, 1.0 - exp(-away * 0.018)); }
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return c; }
