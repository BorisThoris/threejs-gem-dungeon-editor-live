// What `compose.wgsl` asks of the world on the land. The same for a floor with a roof is `roof.wgsl`.
const ABOVE: bool = true;
/// The light there is without a lamp; how much of a lamp's one sees by it.
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> vec4f {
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
    return vec4f(day, 1.0 - 0.8 * sky * min(luma(g.fill.rgb) * 1.6, 1.0));
}
/// What there is on a way where the picture has nothing: the sky, or as much of it as gets to a place.
fn open_air(p: vec3f, way: vec3f, bare: bool, dots: f32) -> vec3f {
    let c = beyond(g.eye.xyz, way, dots, bare);
    if (bare) { return c; }
    return c * opened(p) * 0.8;
}
/// How much of the sky is over a point.
fn overhead(p: vec3f) -> f32 { return opened(p); }
/// The sun itself, in water.
fn sun_in(way: vec3f) -> vec3f { return g.sunlight.rgb * step(0.985, dot(way, g.sun.xyz)) * 0.8; }
/// Far things go the colour of the air. Under a roof the dark takes them.
fn far_off(c: vec3f, away: f32, sky: f32) -> vec3f {
    let haze = (1.0 - exp(-away * 0.0065)) * smoothstep(0.1, 0.5, sky);
    return mix(c, mix(g.horizon.rgb, g.zenith.rgb, 0.15), haze);
}
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return weather(c, px, p, n, way, away); }
/// Corners that no sky gets into. In what rooms the land has they are as dark as the rest: four more looks are not worth their length here.
fn cornered(px: vec2i, p: vec3f, n: vec3f, away: f32) -> f32 { return 0.0; }
