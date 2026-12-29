// What falls and what hangs in the air under an open sky, for `compose.wgsl` to lay over the finished light.

/// Whether what falls gets to a point: nothing solid there, and no roof over it.
fn under_open(p: vec3f) -> bool {
    let t = vec2i(floor(p.xy)); let o = tile_at(t);
    if (p.x < 0.0 || p.y < 0.0 || p.x >= g.out_.z || p.y >= g.out_.w || skyward(o)) { return true; }
    return p.z > high(t, 1).x - select(0.02, 0.5, o.r > 0.5 && o.g > 0.5);
}

/// Far off what falls is a haze. The drops and flakes themselves are grains: `falling.rs`.
fn weather(c_in: vec3f, px: vec2i, p: vec3f, n: vec3f, way: vec3f, away: f32) -> vec3f {
    var c = c_in;
    if (g.fall.x > 0.01) { c = mix(c, g.fill.rgb * 0.42, (1.0 - exp(-away * 0.022 * g.fall.x)) * 0.8); }
    if (g.fall.y > 0.01) { c = mix(c, g.fill.rgb * 0.75, (1.0 - exp(-away * 0.03 * g.fall.y)) * 0.85); }
    return c;
}

/// What the weather leaves on open ground: snow by the cell, the ground dark and wet where it has gone, rime. `n` leans with the
/// snow's own lie; `gloss` is how much of it shines, 0 to 1.
struct Lies { rgb: vec3f, gloss: f32, lean: vec2f }
/// Half of one step on the card. Even the lightest dusting shows at the centre of its cell.
/// Feet have already sunk the snow in the simulation. Packing changes its colour and shine below.
const SNOW_EDGE: f32 = 0.5 / 15.0;
fn heaped(s: vec3f, up: f32) -> f32 { return s.x * mix(0.35, 1.0, up); }
/// Loose, it is ice full of air, and throws nearly everything back. Water and feet drive the air out.
fn snowy(s: vec3f) -> vec3f {
    let ice = to_linear(textureLoad(ground, vec2i(ICE * 3, i32(CELLS) * MAP), 0).rgb);
    return mix(vec3f(0.83, 0.87, 0.92), mix(ice, vec3f(0.42, 0.47, 0.54), 0.5), clamp(0.2 * s.y + 0.15 * s.z + 0.6 * smoothstep(0.7, 0.95, s.z), 0.0, 1.0));
}
/// The same as `lies` on what somebody built, in short: the dungeon is drawn by the program this is in, and has to pay for it.
/// `out_`: which way it faces. `under`: how far a point of a wall is below its open top, whose snow hangs over the edge a little.
fn lies_built(rgb: vec3f, p: vec3f, out_: vec3f, under: f32) -> Lies {
    // Under a roof there is none, whatever lies on the wall: that goes by what is before the face.
    let to = p + out_ * 0.02; var c = cell_at(vec2i(floor(to.xy)));
    if (!c.solid && c.ceil < 90.0 && to.z < c.ceil + 0.1) { return Lies(rgb, 0.0, vec2f(0.0)); }
    // What hangs over an edge lies on the wall, a little way in.
    let up = select(0.4, 1.0, out_.z > 0.5); let hung = under < 0.4;
    let by = select(to.xy, p.xy - out_.xy * 0.2, hung);
    if (hung) { c = cell_at(vec2i(floor(by))); }
    let q = floor(by * 16.0); let at = (q + 0.5) / 16.0;
    // The cells under a roof are the floor's, and what lies on it has others. Rock and walls have their own.
    var s = vec3f(0.0);
    if (c.solid || c.ceil > 90.0) { s = snow_at(at, true).xyz; } else { s = roof_snow(at); }
    let deep = heaped(s, 1.0);
    if (hung && floor(under * 16.0) / 16.0 < 0.4 * deep - 0.03) { return Lies(snowy(s), 0.0, vec2f(0.0)); }
    // It lies on top of things, and a wall has only the wet of it.
    if (up > 0.5 && deep > SNOW_EDGE) { return Lies(snowy(s), 0.7 * smoothstep(0.7, 0.95, s.z), vec2f(0.0)); }
    let damp = floor(max(g.soak.x, s.y) * up * 4.0 + 0.5) / 4.0;
    return Lies(rgb * (1.0 - 0.45 * damp), 0.36 * damp, vec2f(0.0));
}
/// Leaves as they lie: `HUES` in tuning.rs.
const LEAVES = array<vec3f, 5>(vec3f(0.202, 0.216, 0.054), vec3f(0.287, 0.093, 0.019), vec3f(0.617, 0.352, 0.034), vec3f(0.238, 0.042, 0.018), vec3f(0.831, 0.679, 0.708));
/// `before`: a little way out from the face. A wall lies just where two tiles meet, and which one `p` is in would be chance.
fn lies(rgb: vec3f, p: vec3f, before: vec3f, up: f32) -> Lies {
    var o = Lies(rgb, 0.0, vec2f(0.0));
    if (!under_open(before)) { return o; }
    // Out in the open over a tile with a roof is on top of it.
    let here = tile_at(vec2i(floor(before.xy))); let roofed = here.r < 0.5 && !skyward(here);
    let q = floor(p.xy * 16.0); let at = (q + 0.5) / 16.0;
    // The next texel towards the eye: where snow ends there, one sees its side; where it begins behind bare ground, the ground is in its shade.
    let to = round(normalize(g.eye.xy - p.xy + vec2f(1e-4, 0.0)));
    // All the places snow is asked for at, from one place in here (`written_out` in lib.rs says why): this one, the next, and
    // round about, for how it leans.
    var s = vec3f(0.0); var traces = 0.0; var deep = 0.0; var next = 0.0; var lean = vec2f(0.0);
    for (var k = 0; k < 6; k++) {
        if (k == 1 && (up <= 0.5 || s.x <= 0.0)) { continue; }
        if (k == 2 && deep <= SNOW_EDGE) { break; }
        let r = q + select(vec2f(0.0), select(-to, to, deep > SNOW_EDGE), k == 1);
        let way = select(vec2f(0.0), select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), k < 4) * (f32(k % 2) * 2.0 - 1.0), k > 1);
        var there = vec3f(0.0);
        let spot = (r + 0.5) / 16.0 + way * 0.2;
        if (roofed) { there = roof_snow(spot); }
        else {
            let below = snow_at(spot, true);
            there = below.xyz;
            if (k == 0) { traces = below.w; }
        }
        if (k > 1) { lean -= way * there.x; continue; }
        let d = heaped(there, up);
        if (k == 0) { s = there; deep = d; } else { next = d; }
    }
    if (deep > SNOW_EDGE) {
        o.rgb = snowy(s);
        if (up > 0.5 && next <= SNOW_EDGE) { o.rgb *= vec3f(0.55, 0.66, 0.84); }
        // Loose or wet it does not shine: what gets in comes out again somewhere near. Only a crust does.
        o.gloss = 0.07 * s.y + 0.7 * smoothstep(0.7, 0.95, s.z);
        o.lean = lean * mix(1.8, 0.9, smoothstep(0.1, 0.3, deep));
        return o;
    }
    // What holds water is dark and shines, and most where the snow has just gone.
    let damp = floor(clamp(max(g.soak.x, s.y) * up, 0.0, 1.0) * 4.0 + 0.5) / 4.0;
    o.gloss = 0.36 * damp;
    if (up > 0.5) {
        // What a leaf comes to lie on: the lump of `sod` that is there on the page of the land, how it leans and how high it stands.
        let lump = textureLoad(t1, vec2i(q), 0); let leans = lump.rg * 2.0 - 1.0;
        // They slide down the side of it, and so out of the cell they fell in: `on_open` in pools.rs says how many there are and whose.
        let v = textureLoad(ground, vec2i(floor((at - 0.5 * leans) * CELLS)), 0);
        let k = i32(v.g * 255.0 + 0.5);
        let hue = i32(v.a * 255.0 + 0.5);
        if (v.r == 0.0 && k < 16 && hue == 4) { o.rgb = mix(o.rgb, LEAVES[4], f32(k & 3) / 3.0); o.gloss *= 0.5; }
        if (v.r == 0.0 && k < 16 && hue < 4 && (k & 3) > 0 && lump.b > 0.0) {
            // How deep it lies: a leaf comes to rest where a lump is darker, which is lower or damper, than the next one up the side, and that
            // one stays bare. The hollows between the tussocks fill first, and what is steep sheds them. The wind of the day has no say:
            // what lies was laid by others, and `litter` moves it.
            let next_up = vec2i(q) + vec2i(round(normalize(vec2f(-0.001, 0.0) - leans)));
            let lower = log2((luma(textureLoad(t0, vec2i(q), 0).rgb) + 0.002) / (luma(textureLoad(t0, next_up, 0).rgb) + 0.002));
            let stands = (lump.b * 255.0 - select(63.0, 69.0, lump.a > 0.0)) * 0.3 + clamp(lower * 8.0, -3.5, 3.5);
            let under = 1.2 * f32(k & 3) - 3.0 - 1.5 * dot(leans, leans) - stands;
            // On top they are dry and pale, and each that lies deeper is darker by a step. All lie as steep as what they lean on.
            if (under > 0.0) { o.rgb = LEAVES[hue] * clamp(1.2 - 0.25 * under, 0.35, 1.2); o.gloss *= 0.5; o.lean = leans * 1.5; }
        }
    }
    o.rgb *= (1.0 - 0.45 * damp) * select(1.0, 0.6, next > SNOW_EDGE);
    // A cold, still dawn (Sky::rime) sets mist, rain, melt and damp left by a pool.
    // Only the contact cell supplies its trace. A roof never borrows damp from the room underneath.
    // Frost from a local cold source is already in stained(), separate from this morning's weather.
    let damp_here = f32((u32(traces * 255.0 + 0.5) >> 5u) & 3u) / 3.0;
    let moisture = max(max(g.fall.z, g.soak.x), max(s.y, damp_here));
    let rime = g.soak.z * (1.0 - hearth(at)) * up * moisture * 0.3;
    o.rgb = mix(o.rgb, vec3f(0.50, 0.58, 0.68), rime);
    return o;
}
