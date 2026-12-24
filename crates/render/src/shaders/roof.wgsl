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
/// Standing water is a dark mirror of the room, broken where a swell has `turned` over. No dither: over so much of the picture it would be grit.
fn in_water(own: vec3f, back: vec3f, light: vec4f, slant: f32, turned: bool, way: vec3f, sky: f32) -> vec3f {
    let much = (0.05 + 0.8 * slant * slant) * select(1.0, 0.25, turned);
    // A flame lies in it in its own colour, however strong.
    let hue = light.rgb / max(max(light.r, light.g), max(light.b, 0.001));
    return mix(own, band(back, 0.5) * vec3f(0.55, 0.7, 0.68), much) + hue * hue * floor(min(light.a, 1.0) * 5.0 + 0.5) / 5.0 * (0.1 + 0.9 * slant) * select(1.0, 0.3, turned);
}
/// The air itself takes a little of everything with distance.
fn far_off(c: vec3f, p: vec3f, away: f32, sky: f32) -> vec3f { return mix(c, g.amb.rgb * 0.05, 1.0 - exp(-away * 0.018)); }
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return c; }
/// How much of the sky over a surface other surfaces take, from 0 to 1: four looks round it, a third of a tile off.
fn cornered(px: vec2i, p: vec3f, n: vec3f, away: f32) -> f32 {
    let far = clamp(0.15 * g.size.y / (away * g.up.w), 3.0, 90.0);
    var shut = 0.0;
    for (var k = 0; k < 4; k++) {
        let q = px + vec2i(vec2f(f32(k & 1) - 0.5, f32(k >> 1u) - 0.5) * far * (1.0 + 0.34 * f32(k)));
        let to = g.eye.xyz + ray(vec2f(q)) * far_of(textureLoad(t1, q, 0)) - p;
        let d = length(to) + 0.01;
        shut += max(dot(to, n) / d - 0.1, 0.0) * smoothstep(1.0, 0.3, d);
    }
    return min(shut * 0.5, 1.0);
}
