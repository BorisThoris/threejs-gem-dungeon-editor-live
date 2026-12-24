// Open country under its sky: the ground by its sort, the faces of rock and earth, and the water of streams and the sea. It is put
// together after level.wgsl, whose `fs` draws whatever somebody built, and takes from there what both have. No picture is read
// here: every colour is a name of the sky's (`tint`).

/// Open country, by its sort (`Soil` in `land.rs`), in the same big pixels as everything else. Where two sorts meet they run
/// into each other raggedly. `up`: where it is on a face.
fn earth(m: Mid, face: bool, up: vec2f, over: bool) -> vec3f {
    // A step in the ground is ground, and not the side of anything.
    let wall = face && m.size.y >= 0.35;
    let own = m.meta_.w & 7u;
    let near = vec4u(m.meta_.y & 7u, (m.meta_.y >> 3u) & 7u, (m.meta_.y >> 6u) | (((m.meta_.w >> 3u) & 1u) << 2u), (m.meta_.w >> 4u) & 7u);
    let at = select(m.at.xy, up, wall);
    let p = floor(at * 16.0);
    var kind = own;
    if (!face && !over) {
        // Whose ground a point has is asked a little way off, and never twice the same way: so the border wanders.
        let off = vec2f(noise(p * 0.11), noise(p * 0.11 + 40.0)) - 0.5 + 0.35 * (vec2f(noise(p * 0.35 + 9.0), noise(p * 0.35 + 70.0)) - 0.5) + 0.2 * (vec2f(hash(p), hash(p + 50.0)) - 0.5);
        let q = (floor(m.uv * 16.0) + 0.5) / 16.0 + off * 1.1;
        let d = vec4f(-q.x, q.x - 1.0, -q.y, q.y - 1.0);
        let most = max(max(d.x, d.y), max(d.z, d.w));
        if (most > 0.0) { if (d.x == most) { kind = near.x; } else if (d.y == most) { kind = near.y; } else if (d.z == most) { kind = near.z; } else { kind = near.w; } }
    }
    // Too far to tell one pixel from the next, it goes even, or it would crawl.
    let sharp = 1.0 - smoothstep(9.0, 26.0, distance(m.at, g.eye.xyz));
    // The grain of a step goes up its face; how it is coloured is the ground's.
    let fine = mix(0.5, hash(floor(select(at, up, face) * 16.0)), sharp);
    let blot = noise(p * 0.12); let broad = noise(at * 0.17 + 5.0);
    let tone = clamp(blot * 0.6 + fine * 0.45 - 0.02, 0.0, 1.0);
    let k = floor(tone * 5.0) / 4.0;
    let b = blight_at(m.at.xy);
    // Deep soil (`rich` in earth.rs) stays green where all about it is dry, but for a bare patch here and there.
    let rich = select(m.base, 0.0, face || own != 1u);
    if (kind == 1u && rich > 0.0 && noise(p * 0.055 + 60.0) * 0.8 + 0.2 * noise(p * 0.3) + 0.12 * (fine - 0.5) > 0.71) { kind = 0u; }
    // Which two colours, the dark one first, how far from one to the other, and how light.
    var dark = PATH_DARK; var much = k; var light = 1.0;
    switch kind {
        case 1u: { return meadow(at, broad - DEEP * rich, fine, k, b) * gleam(at); }
        case 2u: { return mix(mix(tint(WOOD_DARK, b), tint(WOOD_LIGHT, b), k), mix(tint(LITTER_DARK, b), tint(LITTER_LIGHT, b), k), floor(clamp((broad - 0.4) * 2.6, 0.0, 1.0) * 3.0 + fine * 0.8) / 3.8).rgb; }
        case 3u: { dark = SAND_DARK; much = 0.35 + 0.65 * k * (0.7 + 0.3 * broad); }
        case 4u: {
            // Rock lies in beds that were bent long ago, each as thick as it likes and no two crags alike; cracks run long, and mostly down.
            let small = noise(at * 0.55 + 17.0);
            let bent = at.y + 4.5 * noise(at * vec2f(0.13, 0.1) + 3.0) + 0.9 * small;
            let lies = bent * 0.9 + 0.4 * sin(bent * 1.7) + 0.25 * sin(bent * 4.1);
            let bed = select(blot, 0.65 * hash(vec2f(floor(lies), 5.0)) + 0.35 * fract(lies), wall);
            let runs = vec2f(p.x + 9.0 * small, p.y * 0.16);
            let crack = step(abs(noise(runs * 0.13 + 21.0) - 0.5), 0.028 * sharp);
            let c = mix(tint(ROCK_DARK, b), tint(ROCK_LIGHT, b), floor((bed * 0.55 + tone * 0.5) * 5.0) / 5.0).rgb * mix(1.0, 0.45, crack);
            if (wall || broad * 0.75 + fine * 0.3 < 0.62) { return c; }
            dark = MEADOW_DARK;
        }
        case 5u: { dark = MARSH_DARK; light = 0.8 + 0.4 * broad; }
        // Turned earth, in rows: the path's, dark from below.
        case 7u: { much = floor(clamp(abs(fract(at.y * 2.0) - 0.5) * 1.4 + fine * 0.45, 0.0, 1.0) * 4.0) * 0.25; light = 0.5; }
        default: {}
    }
    return mix(tint(dark, b), tint(dark + 1, b), much).rgb * light;
}

/// Which way ground nobody laid faces.
fn lies_to(m: Mid, wall: bool, w: Way, facing: vec3f) -> vec3f {
    if ((m.meta_.x & 15u) == 1u) { let q = floor(m.at.xy * 3.0); return normalize(vec3f(hash(q) - 0.5, hash(q + 9.0) - 0.5, -1.2)); }
    // A hillside takes the light as one, however it is cut.
    if (!wall) { return normalize(vec3f(m.lean, 1.0)); }
    if (m.size.y < 0.35) { return normalize(w.out_ * 0.25 + vec3f(0.0, 0.0, 1.0)); }
    // Worn rock: big soft hollows and a grain that runs up and down, never blocks in rows.
    let q = floor(vec2f(dot(m.at, w.side), m.at.z) * 16.0) / 16.0;
    return normalize(facing + w.side * ((noise(q * vec2f(1.1, 0.5) + 3.0) - 0.5) * 1.1 + (noise(q * vec2f(4.0, 1.3)) - 0.5) * 0.6) + w.top * ((noise(q * 0.8 + 40.0) - 0.42) * 1.0 + (noise(q * vec2f(2.0, 3.0) + 9.0) - 0.5) * 0.5));
}

/// Water out of doors.
fn shore(m: Mid, by: u32, e: vec4f, ao: f32) -> Seen {
    let q = floor(m.at.xy * PPU) / PPU * vec2f(2.1, 2.9);
    let v = waves(q); let laps = lap(by, e);
    let color = foam(tint(WATER, blight_at(m.at.xy)).rgb * (0.7 + 0.6 * v.w * 0.66), laps, q);
    // It has no kerb: sand runs out under it, further here than there, and is dark where it is wet.
    let p = floor(m.at.xy * 16.0);
    let cut = vec4f(length(e.xz), length(e.yz), length(e.xw), length(e.yw));
    let near = min(laps, min(min(select(9.0, cut.x, (by & 16u) != 0u), select(9.0, cut.y, (by & 32u) != 0u)), min(select(9.0, cut.z, (by & 64u) != 0u), select(9.0, cut.w, (by & 128u) != 0u))));
    let reach = 0.1 + 0.75 * noise(p * 0.09 + 3.0) + 0.12 * (hash(p) - 0.5) + 0.03 * sin(g.eye.w * 0.8);
    if (near >= reach) { return Seen(color, v.xyz, 1.0, 0.0, false); }
    let dry = clamp((reach - near) * 3.0, 0.0, 1.0); let ill = blight_at(p / 16.0);
    let sand = mix(tint(SAND_DARK, ill), tint(SAND_LIGHT, ill), 0.35 + 0.4 * hash(p)).rgb * mix(0.42, 1.0, floor(dry * 4.0) / 4.0) * ao;
    return Seen(sand, vec3f(0.0, 0.0, 1.0), 0.3 * (1.0 - dry), 0.0, false);
}

/// Big soft patches of wear, so an eight-tile pattern never reads as one.
fn worn(m: Mid, wall: bool, side: vec3f) -> f32 { return 0.82 + 0.36 * noise(select(m.at.xy, vec2f(dot(m.at, side), m.at.z), wall) * 0.6 + 7.0); }
@fragment fn fs_land(m: Mid) -> Surface {
    let kind = m.meta_.x & 15u; let by = m.meta_.z;
    let wall = kind >= 2u && kind <= 5u;
    let w = way_of(kind); let e = edges(m); let ao = dark(by, wall, e);
    // Which way it really faces, for rock that is not square to the tiles.
    let facing = faces(m.real);
    // Holes in it have a page, and that has to know here how it is squeezed.
    let uv = on_wall(m.at, w.out_, LOWEST); let size = vec2f(textureDimensions(wall_color));
    let fine = squeeze(dpdx(uv) * size, dpdy(uv) * size).fine;
    var s = Seen(vec3f(0.0), w.out_, 0.0, 0.0, false);
    if (kind == 6u) { s = shore(m, by, e, ao); }
    else {
        s.color = earth(m, wall, vec2f(dot(m.at, w.side), m.at.z), kind == 1u) * worn(m, wall, w.side);
        s.n = lies_to(m, wall, w, facing);
        if (kind != 1u) {
            let on = lies(s.color, m.at, m.at + w.out_ * select(0.0, 0.05, wall), select(1.0, 0.4, wall));
            s.color = on.rgb; s.gloss = on.gloss;
            if (!wall) { s.n = normalize(s.n + vec3f(on.lean, 0.0)); }
        }
        // Earth and rock are stone inside.
        if (wall) { let k = broken(m.at, w.out_, 1, vec2f(fine / size.x, 0.0), vec2f(0.0, fine / size.y), s.color, s.n); s.color = k.color; s.n = k.n; }
        if (kind == 1u) { s.color *= 0.8; }
        if (wall || kind == 1u) { s.color = sooted(m, wall, w, 1, e.w, ao, s.color).color; }
        s.color *= ao;
    }
    return covered(m, wall, w, ao, s);
}
