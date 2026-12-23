// What `compose.wgsl` asks of the world, on the land. The same for a floor with a roof is `roof.wgsl`.
const ABOVE: bool = true;
/// How much of the sun gets past the clouds: 1 where there is none in the way.
fn cloud_shade(at: vec3f) -> f32 {
    if (g.sunlight.w <= 0.02) { return 1.0; }
    let edge = 0.62 - 0.3 * g.sunlight.w;
    return 1.0 - 0.72 * smoothstep(edge, edge + 0.12, noise4(at.xy * 0.045 - vec2f(g.horizon.w * 0.02, g.horizon.w * 0.007)));
}
/// How open to the sky the place in this pixel is, and how much of the sun gets to it. Found out once and kept: these are the long
/// ones, and a compiler that writes them out at every call takes seconds over it.
var<private> open_here: f32;
var<private> sun_here: f32;
/// How wrong things are there: see `blight_at`.
var<private> ill_here: f32;
fn enter(p: vec3f, n: vec3f) {
    let at = (vec3f(texel_of(p, n)) + 0.5) / PPU + n * 0.06;
    open_here = opened(at);
    ill_here = blight_at(p.xy);
    sun_here = 0.0;
    if (dot(n, g.sun.xyz) > 0.0 && g.sunlight.r > 0.004) { sun_here = cloud_shade(at) * sunlit(at, g.sun.xyz); }
}
/// What stands in the water is as open as the water, and in the sun if it faces it.
fn mirrored_in() { sun_here = 1.0; }
/// Under the open sky nothing throws a lamp's light back: it ends sooner, and has an edge.
/// It is a flame's light too, so that green by night is not the green of noon.
fn lamplight(l: vec3f) -> vec3f { return l * mix(vec3f(1.0), vec3f(0.72, 0.5, 0.34) * smoothstep(0.03, 0.42, luma(l)), open_here); }
/// Nor is there dust for a beam to hang in.
fn dust() -> f32 { return 1.0 - open_here; }
/// The light there is without a lamp, and how much of a lamp's one sees by it.
fn daylight(p: vec3f, n: vec3f, faint: vec3f) -> vec4f {
    let sky = open_here;
    // From above the blue of the sky, from below what the ground throws back. The side away from the sun gets less of either: that
    // is what gives a thing its shape.
    let square = dot(n, g.sun.xyz);
    let b = ill_here;
    var day = mix(faint, mix(tint(BOUNCE, b).rgb, tint(SHADE, b).rgb, stepped(0.5 + 0.5 * n.z, 6.0, 0.5)) * (0.5 + 0.5 * stepped(clamp(0.6 + 0.6 * square, 0.0, 1.0), 4.0, 0.5)), sky);
    if (square > 0.0 && g.sunlight.r > 0.004) {
        let light = mix(g.sunlight.rgb, g.ill[SUN].rgb * g.fair[SUN].a, b);
        day += light * square * sun_here;
    }
    // By day an eye sees little of a lantern.
    return vec4f(day, 1.0 - 0.8 * sky * min(luma(g.fill.rgb) * 1.6, 1.0));
}
/// What there is in a direction where the picture has nothing: the sky, or as much of it as gets to a place.
fn open_air(p: vec3f, way: vec3f, bare: bool, dots: f32) -> vec3f {
    let c = beyond(g.eye.xyz, way, dots, bare);
    if (bare) { return c; }
    return c * open_here * 0.8;
}
/// How much of the sky is over the place in this pixel.
fn overhead(p: vec3f) -> f32 { return open_here; }
/// The sun itself, in water.
fn sun_in(way: vec3f) -> vec3f { return g.sunlight.rgb * step(0.985, dot(way, g.sun.xyz)) * 0.8; }
/// Far things go the colour of the air; under a roof the dark takes them.
fn far_off(c: vec3f, away: f32, sky: f32) -> vec3f {
    return mix(c, tint(HAZE, ill_here).rgb, (1.0 - exp(-away * 0.0065)) * smoothstep(0.1, 0.5, sky));
}
fn weathered(c: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f { return weather(c, px, p, n, way, away); }
