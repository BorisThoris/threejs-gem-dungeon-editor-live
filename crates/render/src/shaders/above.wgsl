// What `compose.wgsl` asks of the world on the land. The same for a floor with a roof is `roof.wgsl`.
const ABOVE: bool = true;
/// The light there is without a lamp; how much of a lamp's one sees by it; how much of the sky is over the place.
struct Day { light: vec3f, lamp: f32, sky: f32 }
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> Day {
    let at = (vec3f(texel_of(p, n)) + 0.5) / PPU + n * 0.06;
    let sky = opened(at);
    var day = mix(faint, g.fill.rgb * (0.62 + 0.38 * n.z), sky);
    let square = dot(n, g.sun.xyz);
    if (square > 0.0 && g.sunlight.r > 0.004) {
        var falls = 1.0;
        // The shadows of clouds go over the land.
        if (g.sunlight.w > 0.02) { falls = 1.0 - 0.65 * smoothstep(0.62 - 0.3 * g.sunlight.w, 0.74 - 0.3 * g.sunlight.w, noise(at.xy * 0.045 - vec2f(g.horizon.w * 0.02, g.horizon.w * 0.007))); }
        day += g.sunlight.rgb * square * falls * sunlit(at, g.sun.xyz);
    }
    // By day an eye sees little of a lantern.
    return Day(day, 1.0 - 0.8 * sky * min(luma(g.fill.rgb) * 1.6, 1.0), sky);
}
/// What there is on a way where the picture has nothing: the sky, or as much of it as gets to a place.
fn open_air(way: vec3f, bare: bool, sky: f32, dots: f32) -> vec3f { return beyond(g.eye.xyz, way, dots, bare) * select(sky * 0.8, 1.0, bare); }
/// Standing water has the sky in it, more the flatter one looks, and the sun itself.
fn in_water(own: vec3f, back: vec3f, light: vec4f, slant: f32, turned: bool, way: vec3f, sky: f32) -> vec3f {
    return mix(own, back, 0.12 + 0.75 * slant * slant * slant) + g.sunlight.rgb * step(0.985, dot(way, g.sun.xyz)) * 0.8 * sky;
}
/// Far things go the colour of the air. Under a roof the dark takes them.
fn far_off(c: vec3f, away: f32, sky: f32) -> vec3f {
    let haze = (1.0 - exp(-away * 0.0065)) * smoothstep(0.1, 0.5, sky);
    return mix(c, mix(g.horizon.rgb, g.zenith.rgb, 0.15), haze);
}
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return weather(c, px, p, n, way, away); }
