// The stars, for whoever looks up from the land and whoever is between two shores: there is one sky.
/// What stands over the land by night is no more than read here: heavens.rs says what lies where on its card.
const HALF_TURN: f32 = TAU * 0.5;
const HEAVENS: vec2i = vec2i(128, 897);
const STARS_AT: i32 = 128;
const RINGS: f32 = 120.0;
fn up_there(x: i32, y: i32) -> vec4f { return textureLoad(ground, HEAVENS + vec2i(x, y), 0); }
/// How many places a ring has.
fn ring_of(row: f32) -> f32 { return max(floor(cos(((row + 0.5) / RINGS - 0.5) * HALF_TURN) * 240.0), 1.0); }
/// The stars stand on a sphere of their own that goes round once a day about a point over the mountains in the north. They come up in the east,
/// as the sun does.
const POLE: vec3f = vec3f(0.0, -0.743, 0.669);
const ASIDE: vec3f = vec3f(0.0, 0.669, 0.743);
/// Where a way meets that sphere: how far round, 0 to 1, and in which ring.
fn on_sphere(way: vec3f) -> vec2f {
    return vec2f(fract((atan2(dot(way, ASIDE), way.x) - g.air.w) / TAU), (asin(clamp(dot(way, POLE), -1.0, 1.0)) / HALF_TURN + 0.5) * RINGS);
}
/// How thick they stand there, 0 to 1. Between two places the grain of the picture says whose light it is.
fn thick(way: vec3f, dots: f32) -> f32 {
    let on = on_sphere(way);
    let by = clamp(floor(on.y + dots - 0.5), 0.0, RINGS - 1.0);
    // A ring closes: past its last place comes its first.
    let many = i32(ring_of(by));
    let near = (i32(floor(on.x * f32(many) + fract(dots * 5.0) - 0.5)) + many) % many;
    return f32(u32(up_there(STARS_AT + near, i32(by)).a * 255.0 + 0.5) & 15u) / 15.0;
}
/// The light of all that are too faint to be seen by themselves, so many of them.
fn faint(glow: f32) -> vec3f { return mix(vec3f(0.07, 0.10, 0.30), vec3f(0.34, 0.26, 0.42), glow) * glow * 0.6; }
/// Those that are bright enough: at most one in a place.
fn stars(way: vec3f) -> vec3f {
    let on = on_sphere(way);
    var c = vec3f(0.0);
    let row = clamp(floor(on.y), 0.0, RINGS - 1.0); let many = ring_of(row);
    let nth = floor(on.x * many);
    let is = up_there(STARS_AT + i32(nth), i32(row));
    if (is.b > 0.0) {
        let bright = is.b;
        // They come out one after another, the bright ones first.
        let out_ = smoothstep(0.0, 0.1, g.fill.w * 1.1 - 1.0 + bright);
        // Where it stands, down to the drawn pixel: most fill one, a few four.
        let lat = ((row + is.g) / RINGS - 0.5) * HALF_TURN;
        let lon = (nth + is.r) / many * TAU + g.air.w;
        let star = vec3f(cos(lat) * cos(lon), 0.0, 0.0) + ASIDE * cos(lat) * sin(lon) + POLE * sin(lat);
        let there = place(g.eye.xyz + star); let here = place(g.eye.xyz + way);
        let apart = floor((there.xy / there.w * vec2f(0.5, -0.5) + 0.5) * g.size.xy) - floor((here.xy / here.w * vec2f(0.5, -0.5) + 0.5) * g.size.xy);
        let size = select(0.0, 1.0, bright > 0.965);
        if (out_ > 0.0 && apart.x >= 0.0 && apart.y >= 0.0 && max(apart.x, apart.y) < (size + 1.0) * speck_wide()) {
            let ink = up_there(STARS_AT + i32(is.a * 255.0 + 0.5) / 16, 122).rgb;
            c += ink * out_ * (0.10 + 0.28 * bright + 1.0 * pow(bright, 7.0));
        }
    }
    return c;
}
