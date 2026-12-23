// What `compose.wgsl` asks of the world on a floor that has a roof. The same for the land is `above.wgsl`, which is far longer: whoever
// has not come out under the sky does not wait for it.
const ABOVE: bool = false;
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
/// How much of the sky over a surface other surfaces take, from 0 to 1: four looks round it, a third of a tile off.
fn cornered(px: vec2i, p: vec3f, n: vec3f, away: f32) -> f32 {
    let far = clamp(0.3 / away / g.up.w * 0.5 * g.size.y, 3.0, 90.0);
    var shut = 0.0;
    for (var k = 0; k < 4; k++) {
        let off = vec2f(f32(k & 1) * 2.0 - 1.0, f32(k / 2) * 2.0 - 1.0) * far * (0.5 + 0.17 * f32(k));
        let q = clamp(px + vec2i(off), vec2i(0), vec2i(g.size.xy) - 1);
        let to = g.eye.xyz + ray(vec2f(q) + 0.5) * far_of(textureLoad(t1, q, 0)) - p;
        let d = length(to);
        shut += clamp(dot(to, n) / max(d, 0.02) - 0.1, 0.0, 1.0) * smoothstep(1.0, 0.3, d);
    }
    return min(shut * 0.5, 1.0);
}
