// What `compose.wgsl` asks of the world on a floor that has a roof. The same for the land is `above.wgsl`, which is far longer: whoever
// has not come out under the sky does not wait for it.
const ABOVE: bool = false;
/// The light there is without a lamp; how much of a lamp's one sees by it; how much of the sky is over the place.
struct Day { light: vec3f, lamp: f32, sky: f32 }
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> Day { return Day(faint, 1.0, 0.0); }
/// What a lamp's light comes to, and how much dust there is for its beam to hang in.
fn lamplight(l: vec3f, sky: f32) -> vec3f { return l; }
fn dust(sky: f32) -> f32 { return 1.0; }
/// What there is on a way where the picture has nothing.
fn open_air(way: vec3f, bare: bool, sky: f32, dots: f32) -> vec3f { return g.amb.rgb * 0.12; }
/// The sun itself, in water.
fn sun_in(way: vec3f) -> vec3f { return vec3f(0.0); }
/// The air itself takes a little of everything with distance.
fn far_off(c: vec3f, p: vec3f, away: f32, sky: f32) -> vec3f { return mix(c, g.amb.rgb * 0.05, 1.0 - exp(-away * 0.018)); }
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return c; }
