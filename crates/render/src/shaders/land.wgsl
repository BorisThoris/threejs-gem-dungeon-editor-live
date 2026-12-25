// Open country under its sky: the ground by its sort, the faces of rock and earth, and the water of streams and the sea. It is put
// together after level.wgsl, whose `fs` draws whatever somebody built, and takes from there what both have. No picture is read
// here: every colour is a name of the sky's (`tint`).

/// The colour of a sort of ground as a whole.
fn sorted(sort: u32, k: f32, b: f32) -> vec3f {
    var dark = PATH_DARK; var light = 1.0;
    switch sort { case 1u: { dark = MEADOW_DARK; } case 2u: { dark = WOOD_DARK; } case 3u: { dark = SAND_DARK; } case 4u: { dark = ROCK_DARK; } case 5u: { dark = MARSH_DARK; } case 7u: { light = 0.5; } default: {} }
    return mix(tint(dark, b), tint(dark + 1, b), k).rgb * light;
}
/// Open ground, lump by lump, as `sod` in core has it and `fields` wrote it down: a tile is `LUMPS` texels of the page each way, and lies
/// there where it lies in the land.
const LUMPS: f32 = 16.0;
struct Ground { color: vec3f, lean: vec2f, high: f32 }
/// `at`: where on the page, in texels, from `least` to `most`; `s`: how it is squeezed there. `sort`: what it is taken for where nobody has looked yet.
fn lumps_at(at: vec2f, least: vec2f, most: vec2f, s: Look, sort: u32, place_: vec2f) -> Ground {
    let page = vec2f(textureDimensions(t0));
    let px = vec2f(s.fine / page.x, 0.0); let py = vec2f(0.0, s.fine / page.y);
    var color = vec4f(0.0); var how = vec4f(0.0);
    for (var k = 0; k < s.looks; k++) {
        let p = clamp(at + s.along * ((f32(k) + 0.5) / f32(s.looks) - 0.5), least, most) / page;
        color += textureSampleGrad(t0, chunky, p, px, py); how += textureSampleGrad(t1, chunky, p, px, py);
    }
    color /= f32(s.looks); how /= f32(s.looks);
    let b = blight_at(place_);
    if (color.a < 0.5) { return Ground(sorted(sort, 0.5, b), vec2f(0.0), 0.0); }
    // What lives on it goes to straw with the year, and shows its pale side where a gust lays it over.
    let live = smoothstep(0.1, 0.25, how.a); let tone = clamp(how.a * 1.35 - 0.34, 0.0, 1.0);
    let c = mix(color.rgb, faded(color.rgb, place_, fract(tone * 3.5), tone, b) * gleam(place_), live);
    return Ground(c, how.rg * 2.0 - 1.0, how.b * 255.0 - 64.0);
}
/// What a face of rock or earth shows, or the underside of some: `Fields::face` has written into `ends` where its lumps are.
fn face_at(m: Mid, wall: bool, s: Look, sort: u32) -> Ground {
    let b = blight_at(m.at.xy);
    if (m.ends.w == 0.0) { return Ground(sorted(sort, 0.5, b), vec2f(0.0), 0.0); }
    let e = round(m.ends * 255.0);
    let first = vec2f(e.x * LUMPS, e.y + 256.0 * e.z - 1024.0);
    let up = select(m.uv.y * LUMPS + floor(m.at.z * LUMPS + 0.01), m.at.z * LUMPS, wall);
    return lumps_at(first + vec2f(m.uv.x * LUMPS, up), vec2f(first.x + 0.5, 0.0), vec2f(first.x + LUMPS - 0.5, 9999.0), s, sort, m.at.xy);
}

/// Water out of doors.
fn shore(m: Mid, by: u32, e: vec4f, ao: f32, bed: Ground) -> Seen {
    let q = floor(m.at.xy * PPU) / PPU * vec2f(2.1, 2.9);
    let v = waves(q); let laps = lap(by, e);
    let color = foam(tint(WATER, blight_at(m.at.xy)).rgb * (0.7 + 0.6 * v.w * 0.66), laps, q);
    // It has no kerb: the sand of its bed comes out at its edge, further where it lies in a bank, and is dark where it is wet.
    let cut = vec4f(length(e.xz), length(e.yz), length(e.xw), length(e.yw));
    let near = min(laps, min(min(select(9.0, cut.x, (by & 16u) != 0u), select(9.0, cut.y, (by & 32u) != 0u)), min(select(9.0, cut.z, (by & 64u) != 0u), select(9.0, cut.w, (by & 128u) != 0u))));
    let reach = clamp(0.4 + bed.high * 0.03, 0.05, 0.95) + 0.03 * sin(g.eye.w * 0.8);
    if (near >= reach) { return Seen(color, v.xyz, 1.0, 0.0, false); }
    let dry = floor(clamp((reach - near) * 3.0, 0.0, 1.0) * 4.0) / 4.0;
    return Seen(bed.color * mix(1.0, 2.1, dry) * ao, normalize(vec3f(bed.lean, 1.0)), 0.3 * (1.0 - dry), 0.0, false);
}

/// A cube of the country past the edge: of what it is and how light, and it takes the light as the slope does that it is part of.
fn afar(m: Mid, w: Way) -> Surface {
    let b = blight_at(m.at.xy); let k = f32(m.meta_.y >> 4u) / 7.0;
    var c = mix(tint(ROCK_DARK, b), tint(ROCK_LIGHT, b), k).rgb * 0.55;
    if ((m.meta_.y & 15u) == 1u) { c = faded(mix(tint(WOOD_DARK, b), tint(MEADOW_LIGHT, b), 0.1 + 0.25 * k).rgb, m.at.xy, 0.5, k, b); }
    if ((m.meta_.y & 15u) == 2u) { c = vec3f(0.72, 0.78, 0.88) * (0.85 + 0.15 * k); }
    var o: Surface;
    o.color = vec4f(c, pack_alpha(0.0, 0.0));
    o.shape = pack_shape(normalize(vec3f(m.lean * 1.4, 0.5) + w.out_ * 0.45), dot(m.real - g.eye.xyz, g.fwd.xyz));
    return o;
}
@fragment fn fs_land(m: Mid) -> Surface {
    let kind = m.meta_.x & 15u; let by = m.meta_.z;
    let wall = kind >= 2u && kind <= 5u;
    let w = way_of(kind); let e = edges(m); let ao = dark(by, wall, e);
    // Which way it really faces, for rock that is not square to the tiles.
    let facing = faces(m.real);
    // Holes in it have a page, and that has to know here how it is squeezed.
    let uv = on_wall(m.at, w.out_, LOWEST); let size = vec2f(textureDimensions(wall_color));
    let fine = squeeze(dpdx(uv) * size, dpdy(uv) * size).fine;
    // A step in the ground is ground, and not the side of anything. All of them read the page from one place in here.
    let face = kind == 1u || (wall && m.size.y >= 0.35);
    let along = vec2f(m.uv.x, m.at.z); let on_page = select(m.at.xy, along, face && wall);
    let seen = squeeze(dpdx(on_page) * LUMPS, dpdy(on_page) * LUMPS);
    if (m.meta_.w == 240u) { return afar(m, w); }
    var on: Ground;
    if (face) { on = face_at(m, wall, seen, m.meta_.w & 7u); } else { on = lumps_at(m.at.xy * LUMPS, vec2f(0.0), vec2f(9999.0), seen, m.meta_.w & 7u, m.at.xy); }
    var s = Seen(vec3f(0.0), w.out_, 0.0, 0.0, false);
    if (kind == 6u) { s = shore(m, by, e, ao, on); }
    else {
        s.color = on.color;
        // A hillside takes the light as one, however it is cut, and every lump on it by its own lean.
        if (face) { s.n = normalize(select(facing, w.out_, kind == 1u) + abs(w.side) * on.lean.x + select(vec3f(0.0, on.lean.y, 0.0), vec3f(0.0, 0.0, on.lean.y), wall)); }
        else { s.n = normalize(select(vec3f(m.lean, 1.0), w.out_ * 0.25 + vec3f(0.0, 0.0, 1.0), wall) + vec3f(on.lean, 0.0)); }
        if (kind != 1u) {
            let fell = lies(s.color, m.at, m.at + w.out_ * select(0.0, 0.05, wall), select(1.0, 0.4, wall));
            s.color = fell.rgb; s.gloss = fell.gloss;
            if (!wall) { s.n = normalize(s.n + vec3f(fell.lean, 0.0)); }
        }
        // Earth and rock are stone inside.
        if (wall) { let k = broken(m.at, w.out_, 1, vec2f(fine / size.x, 0.0), vec2f(0.0, fine / size.y), s.color, s.n); s.color = k.color; s.n = k.n; }
        if (kind == 1u) { s.color *= 0.8; }
        if (wall || kind == 1u) { s.color = sooted(m, wall, w, 1, e.w, ao, s.color).color; }
        s.color *= ao;
    }
    return covered(m, wall, w, ao, s);
}
