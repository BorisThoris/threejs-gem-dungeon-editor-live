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
    let dark = mix(tint(CLOUD_HEAVY, blight).rgb * (1.0 - 0.45 * g.clouds.z), tint(CLOUD_SHADE, blight).rgb * (1.0 - 0.3 * g.clouds.z), min(v * 3.0, 1.0));
    return mix(mix(dark, tint(CLOUD_LIT, blight).rgb * (1.0 - 0.3 * g.clouds.z), clamp((v - 0.28) / 0.55, 0.0, 1.0)), tint(CLOUD_RIM, blight).rgb, rim);
}
/// Rain that hangs under a cloud far off: streaks, leaning the way the wind blows, thicker the more of it one looks through.
fn showers(way: vec3f, under: vec3f, blight: f32, dots: f32) -> vec3f {
    if (g.clouds.z <= 0.0 || way.z > 0.4) { return under; }
    let end = min((LOFT - g.eye.z) / max(way.z, 0.02), 260.0);
    let lean = g.wind.xy * 0.09;
    var much = 0.0;
    for (var k = 0; k < 10; k++) {
        let far = 40.0 + (end - 40.0) * (f32(k) + dots) / 10.0;
        let p = g.eye.xyz + way * far;
        // What is low has been falling for longer, and the wind has had it.
        let c = vec2i(floor((p.xy - lean * (LOFT - p.z) - g.clouds.xy) / PUFF));
        much += textureLoad(ground, vec2i(256 + (c.x & 127), CLOUDS + (c.y & 127)), 0).r;
    }
    let to = atan2(way.y, way.x);
    let streak = noise(vec2f((to + way.z * dot(lean, vec2f(-sin(to), cos(to)))) * 110.0, way.z * 7.0 + select(g.eye.w, 0.0, g.wet.z > 0.5) * 1.4));
    let thick = (1.0 - smoothstep(0.18, 0.4, way.z)) * (1.0 - exp(-much / 10.0 * max(end - 40.0, 0.0) * 0.012 * (0.55 + 0.9 * streak)));
    return mix(under, mix(tint(CLOUD_HEAVY, blight).rgb, tint(CLOUD_SHADE, blight).rgb, 0.3) * (1.0 - 0.3 * g.clouds.z), floor(thick * 8.0 + dots) / 8.0 * 0.85);
}
fn tone_at(c: vec3i) -> f32 { return f32((grains_at(c) >> (u32(c.z % 7) * 4u)) & 15u); }
/// The clouds in a direction, before what is behind them.
fn clouded(way: vec3f, under: vec3f, blight: f32, dots: f32) -> vec3f {
    if (way.z < 0.03) { return under; }
    let near = (LOFT - g.eye.z) / way.z;
    let most = min(near + PUFF * f32(LAYERS) / way.z, 400.0);
    if (near > most) { return under; }
    let from_ = vec3f(g.eye.xy + way.xy * near - g.clouds.xy, 0.0) / PUFF;
    var cell = vec3i(vec2i(floor(from_.xy)), 0);
    let st = select(vec3i(-1), vec3i(1), way > vec3f(0.0));
    let inv = 1.0 / max(abs(way), vec3f(1e-4));
    let f = from_ - floor(from_);
    var next = select(f, 1.0 - f, way > vec3f(0.0)) * inv;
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
            // A grain is a ball a little too big for its place, none quite in the middle of it, cut off where the next one begins.
            let own = hash(vec2f(cell.xy & vec2i(127)) + f32(cell.z) * 17.0);
            let o = vec3f(cell) + 0.5 + (fract(own * vec3f(1.0, 57.0, 131.0)) - 0.5) * 0.3 - from_; let k = dot(o, way);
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
            t += f32(clear - 1u) * min(inv.x, inv.y);
            let p = from_ + way * t;
            cell = vec3i(floor(p));
            next = select(from_ - vec3f(cell), vec3f(cell) + 1.0 - from_, way > vec3f(0.0)) * inv;
        }
        else {
            // Into whichever is next: across, along or up.
            t = min(next.x, min(next.y, next.z));
            let into = next <= vec3f(t);
            next += select(vec3f(0.0), inv, into);
            cell += select(vec3i(0), st, into);
        }
        if (cell.z >= LAYERS || near + t * PUFF > most) { return under; }
    }
    if (lit < 0.0) { return under; }
    // Whole tones, and between two of them a narrow belt where both lie mixed, by the cloud's own texels.
    let u = lit * 9.0;
    let mixed = clamp((fract(u) - 0.5) * 2.2 + 0.5, 0.0, 1.0) > bayer3(vec3i(floor(at * 5.0)));
    let v = (floor(u) + select(0.0, 1.0, mixed)) / 9.0;
    // Against the sun the edge shines: where there is nothing more a little further on, its light comes through.
    let past = vec3i(floor(at + way * 3.0));
    let thin = past.z >= LAYERS || tone_at(past) < 0.5;
    let rim = select(0.0, smoothstep(0.72, 1.0, dot(way, g.sun.xyz)), thin);
    return mix(under, cloud_tint(v * v, rim, blight), floor((1.0 - smoothstep(150.0, 400.0, near + length(at - from_) * PUFF)) * 8.0 + dots) / 8.0);
}
/// How much of the sun gets past the clouds to a point of the land: 1 for all of it.
fn cloud_shade(p: vec3f) -> f32 {
    let to = g.sun.xyz / max(g.sun.z, 0.2);
    // The rim of a shadow is mixed, as the steps of light are.
    let rim = (bayer(vec2i(floor(p.xy * 8.0))) - 0.5) * PUFF * 0.8;
    let at = (p.xy + to.xy * (LOFT + PUFF - p.z) + rim - g.clouds.xy) / PUFF;
    return select(1.0, 0.42, (grains_at(vec3i(vec2i(floor(at)), 0)) & 0x0fffffffu) != 0u);
}
