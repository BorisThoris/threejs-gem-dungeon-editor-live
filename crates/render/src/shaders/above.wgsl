// What `compose.wgsl` asks of the world on the land. The same for a floor with a roof is `roof.wgsl`.
const ABOVE: bool = true;
/// How much of the sun gets past the clouds: 1 where there is none in the way.
fn cloud_shade(at: vec3f) -> f32 {
    if (g.sunlight.w <= 0.02) { return 1.0; }
    let edge = 0.62 - 0.3 * g.sunlight.w;
    return 1.0 - 0.72 * smoothstep(edge, edge + 0.12, noise(at.xy * 0.045 - vec2f(g.horizon.w * 0.02, g.horizon.w * 0.007)));
}
/// The light there is without a lamp; how much of a lamp's one sees by it; how much of the sky is over the place.
struct Day { light: vec3f, lamp: f32, sky: f32 }
fn daylight(p: vec3f, n: vec3f, faint: vec3f, hangs: bool) -> Day {
    let at = (vec3f(texel_of(p, n)) + 0.5) / PPU + n * 0.06;
    let sky = opened(at);
    let b = blight_at(at.xy);
    // From above the blue of the sky, from below what the ground throws back. The side away from the sun gets less of either: that
    // is what gives a thing its shape.
    var square = dot(n, g.sun.xyz);
    // The sun comes through a sheet of water from behind too.
    if (hangs) { square = max(square, 0.3 + 0.5 * abs(square)); }
    var day = mix(faint, mix(tint(BOUNCE, b).rgb, tint(SHADE, b).rgb, stepped(0.5 + 0.5 * n.z, 6.0, 0.5)) * (0.5 + 0.5 * stepped(clamp(0.6 + 0.6 * square, 0.0, 1.0), 4.0, 0.5)), sky);
    if (square > 0.0 && g.sunlight.r > 0.004) {
        day += mix(g.sunlight.rgb, g.ill[SUN].rgb * g.fair[SUN].a, b) * square * cloud_shade(at) * sunlit(at, g.sun.xyz);
    }
    // By day an eye sees little of a lantern.
    return Day(day, 1.0 - 0.8 * sky * min(luma(g.fill.rgb) * 1.6, 1.0), sky);
}
/// Under the open sky nothing throws a lamp's light back: it ends sooner, and has an edge.
/// It is a flame's light too, so that green by night is not the green of noon.
fn lamplight(l: vec3f, sky: f32) -> vec3f { return l * mix(vec3f(1.0), vec3f(0.72, 0.5, 0.34) * smoothstep(0.03, 0.42, luma(l)), sky); }
/// What there is on a way where the picture has nothing: the sky, or as much of it as gets to a place.
fn open_air(way: vec3f, bare: bool, sky: f32, dots: f32) -> vec3f { return beyond(g.eye.xyz, way, dots, bare) * select(sky * 0.8, 1.0, bare); }
/// Standing water has the sky in it, more the flatter one looks, and the sun itself.
fn in_water(own: vec3f, back: vec3f, light: vec4f, slant: f32, turned: bool, way: vec3f, sky: f32) -> vec3f {
    return mix(own, back, 0.12 + 0.75 * slant * slant * slant) + g.sunlight.rgb * step(0.985, dot(way, g.sun.xyz)) * 0.8 * sky;
}
/// Far things go the colour of the air. Under a roof the dark takes them.
fn far_off(c: vec3f, p: vec3f, away: f32, sky: f32) -> vec3f {
    return mix(c, tint(HAZE, blight_at(p.xy)).rgb, (1.0 - exp(-away * 0.0065)) * smoothstep(0.1, 0.5, sky));
}
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return weather(c, px, p, n, way, away); }
/// Corners that no sky gets into. In what rooms the land has they are as dark as the rest: four more looks are not worth their length here.
fn cornered(px: vec2i, p: vec3f, n: vec3f, away: f32) -> f32 { return 0.0; }
