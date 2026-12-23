// What `compose.wgsl` asks of the world on a floor that has a roof. The same for the land is `above.wgsl`, which is far longer: whoever
// has not come out under the sky does not wait for it.
const ABOVE: bool = false;
/// The light there is without a lamp; how much of a lamp's one sees by it; how much of the sky is over the place.
struct Day { light: vec3f, lamp: f32, sky: f32 }
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> Day { return Day(faint, 1.0, 0.0); }
/// What there is on a way where the picture has nothing.
fn open_air(way: vec3f, bare: bool, sky: f32, dots: f32) -> vec3f { return g.amb.rgb * 0.12; }
/// Standing water is a dark mirror of the room, broken where a swell has `turned` over. No dither: over so much of the picture it would be grit.
fn in_water(own: vec3f, back: vec3f, light: vec4f, slant: f32, turned: bool, way: vec3f, sky: f32) -> vec3f {
    let much = (0.05 + 0.8 * slant * slant) * select(1.0, 0.25, turned);
    // A flame lies in it in its own colour, however strong.
    let hue = light.rgb / max(max(light.r, light.g), max(light.b, 0.001));
    return mix(own, band(back, 0.5) * vec3f(0.55, 0.7, 0.68), much) + hue * hue * floor(min(light.a, 1.0) * 5.0 + 0.5) / 5.0 * (0.1 + 0.9 * slant) * select(1.0, 0.3, turned);
}
/// The air itself takes a little of everything with distance.
fn far_off(c: vec3f, away: f32, sky: f32) -> vec3f { return mix(c, g.amb.rgb * 0.05, 1.0 - exp(-away * 0.018)); }
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return c; }
