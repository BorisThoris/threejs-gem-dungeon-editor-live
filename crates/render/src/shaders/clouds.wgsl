// Clouds over the land: grains of water a few tiles across, in a grid that goes with the wind (clouds.rs, here and in the rules).
const PUFF: f32 = 3.0;
const LOFT: f32 = 44.0;
const LAYERS: i32 = 14;
const CLOUDS: i32 = 769; // the row of the ground's picture where they begin
/// Half a column, seven grains of four bits: 0 for none, else its tone and one. The top four bits: how far off the nearest cloud is.
fn grains_at(c: vec3i) -> u32 {
    let t = vec4u(textureLoad(ground, vec2i((c.x & 127) * 2 + c.z / 7, CLOUDS + (c.y & 127)), 0) * 255.0 + 0.5);
    return t.x | (t.y << 8u) | (t.z << 16u) | (t.w << 24u);
}
/// What a cloud looks like, from the dark of a heavy underside, 0, to full sun, 1; `rim` for a thin edge before the sun.
fn cloud_tint(v: f32, rim: f32, blight: f32) -> vec3f {
    // What is about to rain is darker than anything that is not.
    let dark = mix(tint(CLOUD_HEAVY, blight).rgb * (1.0 - 0.2 * g.clouds.z), tint(CLOUD_SHADE, blight).rgb, min(v * 3.0, 1.0));
    return mix(mix(dark, tint(CLOUD_LIT, blight).rgb, clamp((v - 0.28) / 0.55, 0.0, 1.0)) * (1.0 - 0.3 * g.clouds.z), tint(CLOUD_RIM, blight).rgb, rim);
}
/// Rain that hangs under a cloud far off: under each column that lets go of its water as much as that gives, leaning the way the wind blows,
/// thicker the more of it one looks through.
fn showers(way: vec3f, under: vec3f, blight: f32, dots: f32) -> vec3f {
    if (g.clouds.z <= 0.0 || way.z > 0.4) { return under; }
    let lean = g.wind.xy * 0.09;
    var much = 0.0; var far = 40.0;
    // Out to 260 tiles, each look a fifth further than the last. It stays by the same columns from one pixel to the next, so that each is seen to hang there.
    for (var k = 0; k < 10; k++) {
        let p = g.eye.xyz + way * far;
        if (p.z > LOFT) { break; }
        // What is low has been falling for longer, and the wind has had it.
        let at = (p.xy - lean * (LOFT - p.z) - g.clouds.xy) / PUFF;
        let c = vec2i(floor(at)); let off = at - floor(at) - 0.5;
        // A grain is round, so most comes down under its middle and none under its corners. By 2.5 it is as much in all as over the whole square.
        much += textureLoad(ground, vec2i(256 + (c.x & 127), CLOUDS + (c.y & 127)), 0).r * max(1.0 - 4.0 * dot(off, off), 0.0) * 2.5 * far * 0.2;
        far *= 1.206;
    }
    let thick = (1.0 - smoothstep(0.18, 0.4, way.z)) * (1.0 - exp(-much * 0.012));
    return mix(under, tint(CLOUD_HEAVY, blight).rgb, floor(thick * 8.0 + dots) / 8.0 * 0.85);
}
fn tone_at(c: vec3i) -> f32 { return f32((grains_at(c) >> (u32(c.z % 7) * 4u)) & 15u); }
/// The clouds in a direction, before what is behind them.
fn clouded(way: vec3f, under: vec3f, blight: f32, dots: f32) -> vec3f {
    let near = (LOFT - g.eye.z) / max(way.z, 0.03);
    if (near > 400.0) { return under; }
    let from_ = vec3f(g.eye.xy + way.xy * near - g.clouds.xy, 0.0) / PUFF;
    var cell = vec3i(vec2i(floor(from_.xy)), 0);
    let ahead = step(vec3f(0.0), way);
    let inv = 1.0 / (way + 1e-6);
    var t = 0.0;
    var lit = -1.0;
    var at = from_;
    // The foot of a cloud is flat: where there is cloud all round, its light goes over from one grain to the next.
    let m = from_.xy - 0.5; let c = vec3i(vec2i(floor(m)), 0); let e = m - floor(m);
    var foot = vec4f(0.0);
    for (var k = 0; k < 4; k++) { foot[k] = tone_at(c + vec3i(k & 1, k >> 1u, 0)); }
    if (all(foot > vec4f(0.5))) { lit = (mix(mix(foot.x, foot.y, e.x), mix(foot.z, foot.w, e.x), e.y) - 1.0) / 14.0; }
    for (var i = 0; i < 120 && lit < 0.0; i++) {
        let half = grains_at(cell);
        let tone = (half >> (u32(cell.z % 7) * 4u)) & 15u;
        if (tone > 0u) {
            // A grain is a ball a little too big for its place, cut off where the next one begins.
            let o = vec3f(cell) + 0.5 - from_; let k = dot(o, way);
            let d = 0.62 - (dot(o, o) - k * k);
            if (d > 0.0) {
                at = from_ + way * (k - sqrt(d));
                lit = clamp(f32(tone - 1u) / 14.0 + 0.1 * dot(normalize(at - from_ - o), g.sun.xyz), 0.0, 1.0);
                break;
            }
        }
        let clear = half >> 28u;
        if (clear > 1u) {
            // Blue sky all round: over it in one go.
            t += f32(clear - 1u) * min(abs(inv.x), abs(inv.y));
            cell = vec3i(floor(from_ + way * t));
        }
        else {
            // Into whichever is next: across, along or up.
            let next = (vec3f(cell) + ahead - from_) * inv;
            t = min(next.x, min(next.y, next.z));
            cell += select(vec3i(0), vec3i(ahead) * 2 - 1, next <= vec3f(t));
        }
        if (cell.z >= LAYERS || near + t * PUFF > 400.0) { return under; }
    }
    if (lit < 0.0) { return under; }
    // Whole tones, and between two of them a narrow belt where both lie mixed, by the cloud's own texels.
    let u = lit * 9.0;
    let v = (floor(u) + step(bayer3(vec3i(floor(at * 5.0))), fract(u) * 2.2 - 0.6)) / 9.0;
    // Against the sun the edge shines: where there is nothing more a little further on, its light comes through.
    let past = vec3i(floor(at + way * 3.0));
    var rim = smoothstep(0.72, 1.0, dot(way, g.sun.xyz));
    if (past.z < LAYERS && tone_at(past) > 0.5) { rim = 0.0; }
    return mix(under, cloud_tint(v * v, rim, blight), floor((1.0 - smoothstep(150.0, 400.0, near + length(at - from_) * PUFF)) * 8.0 + dots) / 8.0);
}
/// How much of the sun gets past the clouds to a point of the land: 1 for all of it.
fn cloud_shade(p: vec3f) -> f32 {
    let to = g.sun.xyz / max(g.sun.z, 0.2);
    let at = (p.xy + to.xy * (LOFT + PUFF - p.z) - g.clouds.xy) / PUFF - 0.5;
    let c = vec2i(floor(at)); let f = at - floor(at);
    let here = grains_at(vec3i(c, 0));
    // Blue sky all round.
    if ((here >> 28u) > 1u) { return 1.0; }
    // A grain is round, and thin at its rim: how much cloud is over a point goes over from each column to the next.
    var much = select(0.0, (1.0 - f.x) * (1.0 - f.y), (here << 4u) != 0u);
    if ((grains_at(vec3i(c + vec2i(1, 0), 0)) << 4u) != 0u) { much += f.x * (1.0 - f.y); }
    if ((grains_at(vec3i(c + vec2i(0, 1), 0)) << 4u) != 0u) { much += (1.0 - f.x) * f.y; }
    if ((grains_at(vec3i(c + vec2i(1, 1), 0)) << 4u) != 0u) { much += f.x * f.y; }
    return mix(1.0, 0.42, smoothstep(0.2, 0.8, much));
}
