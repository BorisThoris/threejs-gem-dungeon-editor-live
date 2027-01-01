// What is on the player's eyes and before them, out of whole large pixels: see pane.rs, which says what each of them is.
// The upper half of `pane` is colours, with how much they hide; the lower how far off lies what is seen there, how it shines, and whether
// anything is there at all.
@group(2) @binding(0) var pane: texture_2d<f32>;
const PANE_H: i32 = 240;
fn pane_dot(v: vec2f) -> vec2i { return vec2i(v / max(g.gaze[0].y, 1.0)); }
/// The scene as it is seen there: a drop turns it over, hot air shakes it. One colour to a large pixel wherever something is in the way.
fn through(v: vec2f, at: vec2i) -> vec3f {
    let bend = textureLoad(pane, at + vec2i(0, PANE_H), 0);
    let heat = g.gaze[0].w;
    var by = round((bend.xy * 255.0 - 128.0) / 8.0);
    // Air over a fire goes by rows, a pixel at a time, and rises as fast as that is hot.
    let row = f32(at.y) + g.gaze[1].x;
    if (heat > 0.0) { by.x += round(sin(row * 0.55) * sin(row * 0.17) * heat * 1.6 * smoothstep(0.25, 0.9, v.y / g.fine.y)); }
    if (bend.a == 0.0 && all(by == vec2f(0.0))) { return textureLoad(t0, vec2i(v) / i32(g.fine.z), 0).rgb; }
    let to = clamp((vec2f(at) + 0.5 + by) * g.gaze[0].y, vec2f(0.0), g.fine.xy - 1.0);
    return textureLoad(t0, vec2i(to) / i32(g.fine.z), 0).rgb;
}
/// What lies there itself, in what light falls on the face.
fn smeared(was: vec3f, at: vec2i) -> vec3f {
    var c = was;
    let own = textureLoad(pane, at, 0); let bend = textureLoad(pane, at + vec2i(0, PANE_H), 0);
    if (own.a > 0.0) {
        let rgb = pow(own.rgb, vec3f(2.2));
        // What is not thick is seen through, and colours that.
        let tint = c * mix(vec3f(1.0), rgb / max(max(rgb.r, max(rgb.g, rgb.b)), 0.01), own.a);
        let lamp = g.hand_color[0].rgb / max(luma(g.hand_color[0].rgb), 0.001);
        c = mix(tint, rgb * mix(vec3f(1.0), min(lamp, vec3f(1.6)), 0.5) * g.gaze[1].a + rgb * luma(c) * 0.35, own.a);
    }
    if (bend.a > 0.25 && bend.a < 0.75) { c += bend.b * pow(own.rgb, vec3f(2.2)) * 0.9; }
    else { c += bend.b * (luma(was) * 0.8 + 0.12 * g.gaze[1].a) * vec3f(1.0, 0.97, 0.9); }
    // What a flash has left: a patch that goes pixel by pixel.
    let after = g.gaze[2];
    if (after.a > 0.0) {
        let q = (vec2f(at) + 0.5) * g.gaze[0].y / g.fine.y - 0.5 * vec2f(g.fine.x / g.fine.y, 1.0);
        if (after.a * 1.5 - length(q * vec2f(1.0, 1.25)) * 4.2 > bayer(at)) { c = c * 0.8 + after.rgb * 0.09; }
    }
    return c;
}
/// The lids, last of all: two edges that go by whole pixels, with lashes on the upper one.
fn lidded(c: vec3f, at: vec2i) -> vec3f {
    let shut = g.gaze[0].x;
    let size = g.fine.xy / g.gaze[0].y; let x = (f32(at.x) + 0.5) / size.x * 2.0 - 1.0; let y = f32(at.y);
    let bow = (1.0 - floor(x * x * 24.0) / 24.0) * 0.2;
    let over = floor((shut * 1.16 - 0.2 + bow * (1.0 - shut)) * size.y * 0.82);
    let under = floor(size.y * (1.2 - 0.4 * shut - bow * (1.0 - shut)));
    // Lash by lash in a row, each two wide and two from the next: short in the middle, longer towards the outer corners, and that way they lean.
    let out_ = abs(x); let down = max(y - over, 0.0);
    let root = i32(floor(f32(at.x) - sign(x) * floor(down * out_)));
    let lash = select(0.0, floor(3.0 + 5.0 * smoothstep(0.1, 0.9, out_)), ((root / 2) & 1) == 0);
    let skin = vec3f(0.05, 0.022, 0.014) * g.gaze[1].a;
    if (y < over || y > under) { return skin * (0.35 + 0.3 * bayer(at)) * step(3.0, max(over - y, y - under)) + skin * 1.3 * step(max(over - y, y - under), 2.0); }
    if (y < over + lash) { return c * 0.12; }
    return c * (1.0 - 0.5 * step(y, over + 9.0));
}
