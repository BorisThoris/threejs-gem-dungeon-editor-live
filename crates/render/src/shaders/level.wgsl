// The floor itself: walls, paving, ceilings and water, one instance per rectangle, built once. `fs` draws what is built, below and
// above; open country has `fs_land` in land.wgsl, and caves `fs_cave` in rock.wgsl, and ribs and bosses of stone `fs_box`. Whatever they share stands here, once. Which draws what: `Slab::program`.
struct In {
    @location(0) pos: vec4f, @location(1) size: vec2f, // w: height of the ground the wall stands on or of a bed under water
    @location(3) lift: vec4i, // how much higher each corner is than the rectangle's, in 512ths; the odd ones are of corners that may slip
    @location(4) east: vec4f, @location(5) south: vec4f, // how steeply the ground falls that way at each corner, in one and a halves
    @location(6) north: vec4f, @location(7) under: vec4f, // how far each corner is moved east and south, in halves: of a wall, first its top
    @location(2) meta_: vec4u, // kind in & 15, 128 if pos.w says where on the page it is, 32 if its layer chars and 64 if the one it turns into does (0 floor, 1 ceiling, 2..5 wall facing east, south, west, north, 6 water), layer and in the high half the one it turns into, neighbours, of a wall under 100 what `settled` says, 253 what fs_cave draws, else over 127 what fs_land draws, 127 earth that has come through a wall, 126 what was inside a wall until somebody broke that (masonry.rs), or of a ceiling: 120 broken open, 100 to 103 a crack that opens, 110 one that has closed, or 1 to 96 how much is asked of it
    @location(8) ends: vec4f, // how far it has, at each corner
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) uv: vec2f,
    @location(2) @interpolate(flat, either) meta_: vec4u, @location(3) @interpolate(flat, either) size: vec2f, @location(4) @interpolate(flat, either) base: f32, @location(5) lean: vec2f,
    @location(6) real: vec3f, // `at` is where it would be if all were straight, and what its grains go by; this is where it is
    @location(7) @interpolate(flat, either) ends: vec4f,
}
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    let c = corner(i);
    var at = v.pos.xyz;
    let e = g.eye.xyz - at;
    // Seen from behind: nothing to draw.
    var away = false;
    // A face with a corner that slips may be seen from a little behind where it stood.
    let slack = select(0.0, 1.5, any((v.lift & vec4i(1)) != vec4i(0)));
    switch v.meta_.x & 15u {
        case 0u, 6u: { away = e.z < 0.0 && all(v.lift / 2 == vec4i(0)); } case 1u: { away = e.z > 0.0; }
        case 2u: { away = e.x < -slack; } case 3u: { away = e.y < -slack; }
        case 4u: { away = e.x > slack; } default: { away = e.y > slack; }
    }
    if (any(v.north != vec4f(0.0)) || any(v.under != vec4f(0.0))) { away = false; }
    switch v.meta_.x & 15u {
        case 2u, 4u: { at.y += c.x * v.size.x; at.z += (1.0 - c.y) * v.size.y; }
        case 3u, 5u: { at.x += c.x * v.size.x; at.z += (1.0 - c.y) * v.size.y; }
        default: { at.x += c.x * v.size.x; at.y += c.y * v.size.y; }
    }
    let k = u32(c.x + 2.0 * c.y);
    var real = at;
    let straight = all(v.north == vec4f(0.0)) && all(v.under == vec4f(0.0));
    let by = select(v.north, v.under, k > 1u);
    real += vec3f(select(by.xy, by.zw, (k & 1u) == 1u) * 0.5, 0.0);
    // Where rock ends nothing is square: a corner that is marked has slipped a little, for all who draw to it alike.
    if ((v.lift[k] & 1) != 0) { real += vec3f(slipped(round(at.xy)), 0.0); }
    real.z += f32(v.lift[k] >> 1u) / 256.0; at.z = real.z;
    if (straight || v.meta_.w > 127u) { at = real; }
    var o: Mid;
    o.lean = vec2f(v.east[k], v.south[k]) * 1.5;
    o.clip = place(real); o.at = at; o.real = real; o.uv = c; o.meta_ = v.meta_; o.size = v.size; o.base = v.pos.w; o.ends = v.ends;
    if (away) { o.clip = vec4f(0.0, 0.0, 0.0, 1.0); }
    return o;
}
/// How ragged a border is: `place::ragged` says the same.
fn ragged(p: vec2f) -> f32 { return 0.1 + 0.4 * noise(p * 0.06) + 0.35 * noise(p * 0.227) + 0.05 * hash(p); }
/// Dark gathers where surfaces meet.
fn nook(d: f32, depth: f32) -> f32 { return mix(depth, 1.0, smoothstep(0.0, 0.6, d)); }
fn ripple(p: vec2f, t: f32) -> f32 { return noise(p + vec2f(t * 0.7, t * 0.2)) + noise(p * 1.9 - vec2f(t * 0.5, t * 0.6)) * 0.5; }

/// Outwards, and to the right and up as someone facing the surface sees it.
struct Way { out_: vec3f, side: vec3f, top: vec3f }
fn way_of(kind: u32) -> Way {
    if (kind == 1u) { return Way(vec3f(0.0, 0.0, -1.0), vec3f(1.0, 0.0, 0.0), vec3f(0.0, -1.0, 0.0)); }
    if (kind < 2u || kind > 5u) { return Way(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), vec3f(0.0, -1.0, 0.0)); }
    let a = f32(kind - 2u);
    let out_ = vec3f(select(0.0, 1.0 - a, a == 0.0 || a == 2.0), select(0.0, 2.0 - a, a == 1.0 || a == 3.0), 0.0);
    return Way(out_, vec3f(out_.y, -out_.x, 0.0), vec3f(0.0, 0.0, 1.0));
}
/// Which way it faces as it stands.
fn faces(at: vec3f) -> vec3f {
    let n = normalize(cross(dpdx(at), dpdy(at)));
    return select(n, -n, dot(n, g.eye.xyz - at) < 0.0);
}
/// How far a point is from the left, the right, the upper and the lower edge of its rectangle. A wall that bends is drawn in bands,
/// and then it is the top and the foot of the whole that count.
fn edges(m: Mid) -> vec4f {
    let kind = m.meta_.x & 15u;
    let band = select(vec2f(0.0), m.lean * 4.0, kind >= 2u && kind <= 5u);
    return vec4f(m.uv.x * m.size.x, (1.0 - m.uv.x) * m.size.x, m.uv.y * m.size.y + band.x, (1.0 - m.uv.y) * m.size.y + band.y);
}
/// How dark it is there for what stands round it.
fn dark(by: u32, wall: bool, e: vec4f) -> f32 {
    let l = e.x; let r = e.y; let u = e.z; let d = e.w;
    var ao = 1.0;
    if ((by & 1u) != 0u) { ao *= nook(l, 0.5); }
    if ((by & 2u) != 0u) { ao *= nook(r, 0.5); }
    if ((by & 4u) != 0u) { ao *= nook(u, 0.5); }
    if ((by & 8u) != 0u) { ao *= nook(d, 0.5); }
    if (!wall) {
        if ((by & 5u) == 0u && (by & 16u) != 0u) { ao *= nook(max(l, u), 0.6); }
        if ((by & 6u) == 0u && (by & 32u) != 0u) { ao *= nook(max(r, u), 0.6); }
        if ((by & 9u) == 0u && (by & 64u) != 0u) { ao *= nook(max(l, d), 0.6); }
        if ((by & 10u) == 0u && (by & 128u) != 0u) { ao *= nook(max(r, d), 0.6); }
    }
    return ao;
}
/// Where the list of the pages of `gem_core::faces` begins in the ground's picture, beside what hangs in the air, and the pages: see faces.rs.
const FACE_LIST: i32 = 897;
const FACES: i32 = 1025;
/// How many cells there are across a page with those of its neighbours, and how many pages side by side.
const PAGE: vec2i = vec2i(6, 85);
/// What a face has at a place: soot, wet and rime, going over from cell to cell; and the four cells about it by what grows there, 0 for
/// nothing, with how far it is from the first of them to the last.
struct Quad { left: vec3f, cells: vec4f, f: vec2f }
fn quad(m: Mid, wall: bool, w: Way) -> Quad {
    var o: Quad;
    let side = select(0, i32(m.meta_.x & 15u) - 2, wall); let turned = wall && (side & 1) == 0;
    let tile = vec2i(floor(m.at.xy - w.out_.xy * 0.5));
    let list = textureLoad(ground, tile + vec2i(MAP * (1 + side / 2), FACE_LIST), 0) * 255.0;
    let k = i32(dot(select(list.xy, list.zw, (side & 1) == 1), vec2f(1.0, 256.0)) + 0.5) - 1;
    if (k < 0) { return o; }
    // The same all over a grain. A page has a column more at each end, and a ceiling's a row; a wall's rows go round.
    let on = (floor(select(m.at.xy, vec2f(select(m.at.x, m.at.y, turned), m.at.z), wall) * GRAINS) + 0.5) / GRAINS - vec2f(select(tile, vec2i(select(tile.x, tile.y, turned), 0), wall));
    var c = on * CELLS - 0.5; c.y = select(c.y + 1.0, min(c.y - 16.0 * floor(c.y / 16.0), 15.0), wall);
    let p = vec2f(vec2i(k % PAGE.y * PAGE.x + 1, FACES + k / PAGE.y * 16));
    let all = textureSampleLevel(ground, smooth_, (p + c + 0.5) / vec2f(textureDimensions(ground)), 0.0);
    o.left = all.rgb;
    if (all.a > 0.0) {
        let i = floor(c); o.f = c - i; let a = vec2i(p + i); let r = vec2i(1, 0); let up = vec2i(0, select(1, 0, i.y > 14.5));
        o.cells = vec4f(textureLoad(ground, a, 0).a, textureLoad(ground, a + r, 0).a, textureLoad(ground, a + up, 0).a, textureLoad(ground, a + up + r, 0).a);
    }
    return o;
}
/// Standing water: which way its waves lean at a place, and how high they are there.
const WAKE: vec2i = vec2i(384, 769);
const WAKE_RISE: f32 = 3.0;
fn waves(p: vec2f) -> vec4f {
    let region = vec3i(round(textureLoad(ground, WAKE, 0).xyz * 255.0));
    let cell = vec2i(floor(p * CELLS)) - region.xy * i32(CELLS);
    let still = vec4f(0.0, 0.0, 1.0, 0.75);
    if (any(cell < vec2i(0)) || any(cell >= vec2i(region.z))) { return still; }
    let here = textureLoad(ground, WAKE + vec2i(0, 1) + cell, 0);
    if (here.a < 0.5) { return still; }
    let wave = (here.rgb * 255.0 - 128.0) / 127.0;
    return vec4f(normalize(vec3f(wave.xy, 1.0)), 0.75 + wave.z);
}
/// How near the nearest edge is that water laps at.
fn lap(by: u32, e: vec4f) -> f32 { return min(min(select(9.0, e.x, (by & 1u) != 0u), select(9.0, e.y, (by & 2u) != 0u)), min(select(9.0, e.z, (by & 4u) != 0u), select(9.0, e.w, (by & 8u) != 0u))); }
/// Foam where it laps at an edge.
fn foam(color: vec3f, near: f32, wave: vec4f) -> vec3f {
    let crest = clamp((wave.w - 0.75) * 5.0 + length(wave.xy) * 3.0, 0.0, 1.0);
    return mix(color, color * 2.0 + vec3f(0.03, 0.05, 0.05), crest * (1.0 - smoothstep(0.02, 0.18, near)));
}

/// Whether it was inside a wall until somebody broke that.
fn raw(m: Mid) -> bool { return m.meta_.w == 126u; }

/// Which of the pages of a wall (`lay::Deep`) such a place shows: by how many grains it lies in from the nearest face the wall had. `lay::grains_in` counts the same.
fn stratum(m: Mid, out_: vec3f) -> i32 {
    let p = (floor(fract(m.at.xy - out_.xy * 0.01) * GRAINS) + 0.5) / GRAINS; let had = vec4<bool>(vec4u(m.meta_.y >> 4u) & vec4u(1u, 2u, 4u, 8u));
    let far = select(vec4f(1.0), vec4f(1.0 - p, p), had);
    return (i32(m.meta_.y & 15u)) + LOOKS * band_of(max(floor(min(min(far.x, far.y), min(far.z, far.w)) * GRAINS), 1.0));
}

/// Where on the page of `pages` a slab marked `PAGED` has its grains (t0: colour, t1: lean and glow), all in grains: from which corner on, how many
/// each way, how far from there this place is, and which way it is seen squeezed. `open_`: what lies beside it there is beside it here.
const ACROSS: u32 = 85u;
const UNDER: f32 = -8.0;
struct Mine { from_: vec2f, size: vec2f, at: vec2f, along: vec2f, turned: bool, open_: bool, /// Whether it is a wall, and nothing that hangs.
    stands: bool, scale: f32 }
/// On a crowded small page four tiles fit a cell. Heights and the direction
/// of a look are still in grains. Only the texture coordinates change.
fn page_corner(address: u32) -> vec2f {
    let cell = address & 16383u;
    let q = max(address >> 14u, 1u) - 1u;
    return (vec2f(f32(cell % ACROSS), f32(cell / ACROSS)) + vec2f(f32(q & 1u), f32(q >> 1u)) * 0.5) * GRAINS;
}
fn mine_of(m: Mid, along: vec2f) -> Mine {
    let code = u32(max(m.base, 0.0)); let cell = code / 64u; let kind = m.meta_.x & 15u;
    // The side of a beam never lies turned: what stands and is marked so is a wall.
    let laid_ = (code & 1u) == 1u && kind >= 2u; let turned = (code & 1u) == 1u && !laid_;
    let size = m.size * GRAINS; let at = m.uv * size;
    let first = page_corner(cell); let row = f32((code / 2u) & 31u);
    if (laid_) {
        // By where it is in the world: its foot may follow the ground, and a step beside it takes in only a part of a tile. `row`: how high its top is.
        let p = dot(m.at.xy, abs(way_of(kind).side.xy));
        return Mine(first, size, vec2f(p - floor(p - m.uv.x * m.size.x + 0.001), row + UNDER - m.at.z) * GRAINS, along, false, true, true, 1.0);
    }
    return Mine(first + vec2f(0.0, row), select(size, size.yx, turned), select(at, at.yx, turned), select(along, along.yx, turned), turned, kind < 2u && (code & 63u) == 0u, false, select(1.0, 0.5, cell >= 16384u));
}
/// How far along, in grains, one sees past the edge of a stone down into a joint, or past a high stone's onto a low one: the first grain whose
/// height the look comes down to. And how far under its top it meets it: more than nothing is the side of a stone. What stands out furthest lies in the plane of the slab.
const HIGHEST: f32 = 1.5;
const SUNK: f32 = 4.0;
/// The same for a wall, whose stones stand out further; and where one is gone one sees in to those behind it.
const PARTED: f32 = 4.0;
const GAPES: f32 = 10.0;
const JUTS: f32 = 2.75;
const BEHIND: f32 = 16.0;
fn sunk_to(mine: Mine, look: vec3f, w: Way) -> vec3f {
    let top_ = select(HIGHEST, JUTS, mine.stands); let all_ = select(SUNK, BEHIND, mine.stands);
    let by = vec2f(dot(look, w.side) * (w.side.x + w.side.y), -dot(look, w.top)) / max(-dot(look, w.out_), 0.001);
    let slant = by * min(1.0, 7.0 / max(length(by), 0.001));
    var deep = 0.0; var under = 0.0; var gapes = 0.0;
    // Steps of a quarter of a grain, as heights are, or a level top would be passed by a little and taken for the side of a stone. Longer ones behind a wall's face.
    for (var i = 0; i < select(17, 33, mine.stands); i++) {
        let high = textureLoad(t1, vec2i(floor(mine.from_ + (mine.at + slant * deep) * mine.scale)), 0).b * 63.75 - 16.0;
        if (i == 0 && !mine.stands && high < -PARTED) { gapes = GAPES; }
        under = max(deep - top_ + high, 0.0);
        if (top_ - high <= deep) { break; }
        if (deep < SUNK) { deep += SUNK / 16.0; } else { deep += 0.75; }
    }
    return vec3f(slant * min(deep, all_), under + gapes);
}

/// Ribs and bosses: each is a box under the roof, `deep` grains deep, and out of it is carved what is on the page. Where a look goes past that nothing is drawn, and
/// that is why they have a program to themselves: a card that finds `discard` in one leaves out nothing of what it draws, though it is hidden, and on a tablet
/// every wall and floor was a quarter dearer for it. So it stands in no other here that draws what is built.
const BOX: u32 = 24u;
@fragment fn fs_box(m: Mid) -> Surface {
    let kind = m.meta_.x & 15u; let wall = kind >= 2u; let w = way_of(kind);
    let uv = select(on_flat(m.at), on_wall(m.at, w.out_, 0.0), wall);
    let size = select(vec2f(textureDimensions(flat_color)), vec2f(textureDimensions(wall_color)), wall);
    let s = squeeze(dpdx(uv) * size, dpdy(uv) * size);
    let facet = faces(m.real);
    let code = u32(max(m.base, 0.0)); let cell = code / 64u; let deep = f32(((code / 2u) & 31u) - BOX);
    // It is on the page as it is on the roof: so far from the corner of the tile in which it begins.
    let corner_ = select(m.at.xy - m.uv * m.size, m.at.xy - abs(w.side.xy) * m.uv.x * m.size.x, wall) - w.out_.xy * 0.01;
    let scale = select(1.0, 0.5, cell >= 16384u);
    let from_ = page_corner(cell) + ((m.at.xy - floor(corner_ + 0.001)) * GRAINS - w.out_.xy * 0.02) * scale;
    var into = vec3f(0.0);
    if (s.fine < 1.2) { into = carved(from_, deep, m.at - g.eye.xyz, select(deep, m.uv.y * deep, wall), scale); if (into.z < 0.0) { discard; } }
    let page = vec2f(textureDimensions(t0)); let along = select(s.along, vec2f(0.0), wall);
    var color = vec3f(0.0); var aux = vec4f(0.0);
    for (var k = 0; k < s.looks; k++) {
        let p = (from_ + (into.xy + along * ((f32(k) + 0.5) / f32(s.looks) - 0.5)) * scale) / page;
        let px = vec2f(s.fine * scale / page.x, 0.0); let py = vec2f(0.0, s.fine * scale / page.y);
        color += textureSampleGrad(t0, chunky, p, px, py).rgb; aux += textureSampleGrad(t1, chunky, p, px, py);
    }
    color /= f32(s.looks); aux /= f32(s.looks);
    let t = aux.rg * 2.0 - 1.0;
    let n = normalize(vec3f(t.x, -t.y, 0.0) + select(w.out_, facet, dot(facet, w.out_) > 0.5) * 0.3);
    // It is as black, wet and cold as the roof it hangs under.
    let k = stained(Seen(color * select(0.8, 1.0, wall), n, 0.06, aux.a, false, clamp(0.5 + (aux.b * 63.75 - 16.0) * 0.15, 0.0, 1.0)), quad(m, false, way_of(1u)).left, false, 1.0);
    var o: Surface;
    o.color = vec4f(k.color, pack_alpha(k.glow, k.gloss));
    o.shape = pack_shape(k.n, dot(m.real - g.eye.xyz, g.fwd.xyz));
    return o;
}
/// How far along the look meets what is carved out, and how far under its lowest there. Less than nothing: it goes past.
fn carved(from_: vec2f, deep: f32, look: vec3f, under: f32, scale: f32) -> vec3f {
    let by = look / max(max(abs(look.x), abs(look.y)), max(abs(look.z), 0.001)) * 0.5;
    var on = vec3f(0.0, 0.0, under);
    for (var i = 0; i < 24; i++) {
        let high = textureLoad(t1, vec2i(floor(from_ + on.xy * scale)), 0).b * 63.75 - 16.0;
        if (high >= on.z - 0.01) { return vec3f(on.xy, high - on.z); }
        on += vec3f(by.xy, -by.z);
        if (on.z < 0.0 || on.z > deep + 0.1) { break; }
    }
    return vec3f(0.0, 0.0, -1.0);
}

@fragment fn fs(m: Mid) -> Surface {
    let kind = m.meta_.x & 15u; let by = m.meta_.z;
    let wall = kind >= 2u && kind <= 5u;
    let w = way_of(kind); let out_ = w.out_; let side = w.side; let top = w.top;
    let at = m.at;
    let water = kind == 6u;
    let flat_uv = on_flat(at); let wall_uv = on_wall(at, out_, LOWEST);
    let inside = raw(m); let shows = wall || inside;
    let size = select(vec2f(textureDimensions(flat_color)), vec2f(textureDimensions(wall_color)), shows);
    // Derivatives of both, whatever the kind: they must not depend on a branch.
    let s = squeeze(select(dpdx(flat_uv), dpdx(wall_uv), wall) * size, select(dpdy(flat_uv), dpdy(wall_uv), wall) * size);
    let gx = vec2f(s.fine / size.x, 0.0); let gy = vec2f(0.0, s.fine / size.y);
    // Which of the two that meet here, square by square, and a dark line where they do. `Floor::laid_at` goes by the same.
    var layer = select(i32(m.meta_.y & 15u), 0, water); var seam = 1.0; var here = m;
    if (any(m.ends > vec4f(0.0))) {
        let p = floor(select(m.at.xy, vec2f(dot(m.at, side), m.at.z), wall) * GRAINS);
        let c = select(m.uv, vec2f(fract((p.x + 0.5) / GRAINS * (side.x + side.y)), 0.0), wall);
        let on = select((p + 0.5) / GRAINS - floor(m.at.xy), c, wall || water);
        let more = mix(mix(m.ends.x, m.ends.y, on.x), mix(m.ends.z, m.ends.w, on.x), on.y) - ragged(p);
        if (more > 0.0) { layer = i32(m.meta_.y >> 4u); here.meta_.x = kind | ((m.meta_.x >> 1u) & 32u); }
        if (abs(more) < 0.02) { seam = 0.62; }
    }
    let uv = select(flat_uv, wall_uv, wall);
    var page_ = layer; if (inside) { page_ = stratum(m, out_); }
    var color = vec3f(0.0); var aux = vec4f(0.0); var high = 0.0;
    let paged = (m.meta_.x & 128u) != 0u;
    let mine = mine_of(m, s.along * vec2f(side.x + side.y, 1.0));
    var into = vec3f(0.0);
    if (paged && mine.open_ && s.fine < 1.2) { into = sunk_to(mine, m.at - g.eye.xyz, w); }
    // What hangs under a roof has no foot for anything to climb.
    let hangs = paged && wall && !mine.stands;
    if (hangs) { here.base = m.at.z - 9.0; } else if (mine.stands && paged) { here.base = m.at.z - edges(m).w; here.meta_.x &= 127u; }
    for (var k = 0; k < select(s.looks, 0, water); k++) {
        let q = uv + s.along / size * ((f32(k) + 0.5) / f32(s.looks) - 0.5);
        if (paged) {
            // Never over the edge of its cell, however small a copy it is taken from.
            let in_ = min(0.5 * max(s.fine, 1.0), 1.5); let page = vec2f(textureDimensions(t0));
            let on = mine.at + into.xy + mine.along * ((f32(k) + 0.5) / f32(s.looks) - 0.5);
            let p = (mine.from_ + select(clamp(on, vec2f(in_), mine.size - in_), on, mine.open_) * mine.scale) / page;
            let px = vec2f(s.fine * mine.scale / page.x, 0.0); let py = vec2f(0.0, s.fine * mine.scale / page.y);
            color += textureSampleGrad(t0, chunky, p, px, py).rgb; aux += textureSampleGrad(t1, chunky, p, px, py);
        }
        else if (shows) { let c = textureSampleGrad(wall_color, chunky, q, page_, gx, gy); color += c.rgb; high += c.a; aux += textureSampleGrad(wall_aux, chunky, q, page_, gx, gy); }
        else { let c = textureSampleGrad(flat_color, chunky, q, layer, gx, gy); color += c.rgb; high += c.a; aux += textureSampleGrad(flat_aux, chunky, q, layer, gx, gy); }
    }
    color *= select(seam, 1.0, paged && mine.stands) / f32(s.looks); aux /= f32(s.looks);
    // A page of stones says it itself.
    high = select(high / f32(s.looks), clamp(0.5 + (aux.b * 63.75 - 16.0) * 0.15, 0.0, 1.0), paged);
    var t = vec3f(aux.rg * 2.0 - 1.0, 0.0);
    // To the right and up on the page is not so on what is drawn from it turned, or from the other end.
    if (paged) { t = vec3f(select(vec2f(t.x * (side.x + side.y), t.y), -t.yx, mine.turned), 0.0); }
    t.z = sqrt(max(1.0 - dot(t.xy, t.xy), 0.0));
    // Light falls on it as it stands: what leans back is brighter, what hangs over is darker.
    let facet = faces(m.real);
    var n = normalize(side * t.x + top * t.y + select(out_, facet, (wall || kind == 1u) && dot(facet, out_) > 0.5) * t.z);
    if (!wall && kind != 1u && any(m.lean != vec2f(0.0))) { n = normalize(n + vec3f(m.lean, 0.0)); }
    // The side of a stone faces whoever looks into the joint, and the deeper down the less light gets there.
    if (into.z > 0.3) { let l = into.xy / max(length(into.xy), 0.001); n = normalize(out_ * 0.35 - side * l.x * (side.x + side.y) + top * l.y); color *= max(0.72 - 0.2 * into.z, select(0.25, 0.06, into.z >= GAPES)); }
    var glow = aux.a; var gloss = 0.06;
    if (g.gas.y > 0.5 && g.sun.w > 0.5 && kind != 1u && !water) { let on = lies_built(color, m.at, out_, select(9.0, m.uv.y * m.size.y, wall && (by & 4u) == 0u)); color = on.rgb; gloss = max(gloss, on.gloss); }
    let e = edges(m);
    // Earth that has come through a wall, or lies on the land: grain by grain what the bank has under that name, as in the heap before
    // it. Round the hole what is broken sticks out, the pale stones of it further and the dark joints less.
    var earth = m.meta_.w == 127u && kind != 1u;
    if (earth) {
        if (wall && lap(by, e) < 0.02 + 0.22 * smoothstep(0.04, 0.16, luma(color))) { earth = false; color *= 0.6; }
        else {
            // None is moist right through, but behind a wall it never dries.
            var ink = to_linear(name_of(EARTH, 0).rgb);
            if (wall && (by & 16u) != 0u) {
                // Same strip as fs_cave. At a join the last texel belongs to this wall.
                let address = u32(round(m.base));
                let x = f32(address & 255u) * LUMPS + clamp(floor(m.uv.x * LUMPS), 0.0, LUMPS - 1.0);
                let y = f32(address >> 8u) - 1024.0 + floor(m.at.z * LUMPS);
                let bed = textureLoad(t0, vec2i(vec2f(x, y)), 0);
                if (bed.a > 0.5) { ink = bed.rgb; }
            }
            color = ink * (0.6 + 0.6 * hash3(floor(m.at * GRAINS) + 5.0)) * select(1.0, 0.7, wall);
            n = facet; glow = 0.0; gloss = 0.0;
        }
    }
    let ao = dark(by, wall, e);
    if (wall) {
        // Behind earth there is only more of it.
        if (!earth && !inside && !hangs) { let k = broken(m.at, out_, layer, gx, gy, color, n, paged); color = k.color; n = k.n; glow *= k.whole; gloss *= k.whole; }
    }
    if (kind == 1u) { color *= 0.8; }
    color *= ao;
    if (water) {
        let bed = to_linear(name_of(f32(m.meta_.y), 0).rgb);
        let wet = basin(m, bed, 0.0, lap(by, e), ao);
        n = wet.n; color = wet.color; gloss = wet.gloss; glow = wet.glow;
    }
    var marked = false;
    // The lens has it: each bay by what is asked of it, with the joints between them dark.
    if (kind == 1u && m.meta_.w > 0u && m.meta_.w <= 96u) {
        let k = f32(m.meta_.w) / 96.0;
        color = to_linear(asked(k)) * select(0.35, 1.0, min(min(e.x, e.y), min(e.z, e.w)) > 0.04); marked = true; glow = 1.0;
    }
    return covered(here, wall, w, ao, Seen(color, n, gloss, glow, marked, high));
}

fn hash3(p: vec3f) -> f32 { return hash(p.xy + p.z * vec2f(31.7, 17.3)); }
/// What a surface is before anything lies on it. `high`: how far the grain stands out over those about it, 0.5 if it does not.
struct Seen { color: vec3f, n: vec3f, gloss: f32, glow: f32, marked: bool, high: f32 }
/// Light goes through the water to the bed and back. Red goes first. A bank whitens only when a wave reaches it.
fn basin(m: Mid, bed: vec3f, relief: f32, near: f32, ao: f32) -> Seen {
    let v = waves(m.at.xy);
    let at_rest = max(m.at.z - m.base, 0.0);
    // Grain relief can change how far the light goes through a wet tile. Only the water level sets which tiles are wet.
    let reach = at_rest * 0.45;
    let deep = max(at_rest - clamp(relief, -reach, reach) + (v.w - 0.75) / WAKE_RISE, 0.0);
    let ink = to_linear(name_of(POOL_WATER, 0).rgb) * 0.18;
    let through = 1.0 / (vec3f(1.0) + deep * vec3f(14.0, 7.0, 5.0));
    let color = foam(mix(ink, bed, through), near, v) * ao;
    return Seen(color, v.xyz, 1.0, 0.0, false, 0.5);
}
/// What char, damp and frost make of it: `left`. Soot comes up a wall from below: it lies in what is hollow and under what hangs over, and hardly
/// on what sticks out. A floor chars from above, last where it is lowest. Water stays in the hollows, and frost begins on the edges.
fn stained(s: Seen, left: vec3f, floor_: bool, ao: f32) -> Seen {
    var o = s;
    let soot = 0.96 * clamp(left.x * select(mix(2.7, 0.9, s.high) * (1.0 - 0.7 * s.n.z), mix(1.3, 2.4, s.high), floor_) - 0.05, 0.0, 1.0);
    let damp = clamp(left.y * mix(1.7, 0.5, s.high), 0.0, 1.0);
    let rime = clamp(left.z * mix(0.5, 1.9, s.high) - 0.12, 0.0, 0.75);
    o.color = mix(s.color * (1.0 - 0.55 * damp) * mix(vec3f(1.0), vec3f(0.05, 0.042, 0.045), soot), RIME * ao, rime);
    o.gloss = max(max(s.gloss, select(0.08, 0.42, floor_) * damp) * (1.0 - soot), 0.2 * rime); o.glow = s.glow * (1.0 - soot);
    return o;
}
/// Whatever lies and grows on it, and out.
fn covered(m: Mid, wall: bool, w: Way, ao: f32, s: Seen) -> Surface {
    let kind = m.meta_.x & 15u; let water = kind == 6u;
    var color = s.color; var n = s.n; var gloss = s.gloss; var glow = s.glow; var marked = s.marked;
    let floor_ = !wall && kind != 1u;
    var left = vec3f(0.0); var q: Quad;
    // What hangs under a roof is no wall: it is as black, wet and cold as that roof.
    let hangs = wall && (m.meta_.x & 128u) != 0u;
    var bare = !marked && !water && !(floor_ && raw(m));
    if (floor_) {
        if (!raw(m)) {
            let l = lying(m.at, m.lean, water, color, ao);
            left = l.left.xzy;
            if (l.is) { color = l.color; glow = l.glow; gloss = max(l.gloss, 0.06); n = normalize(mix(n, l.n, l.over)); marked = l.marked; bare = false; }
            else { color *= 1.0 - 0.38 * l.over; }
        }
    } else {
        if (hangs) { q = quad(m, false, way_of(1u)); } else { q = quad(m, wall, w); }
        left = q.left;
        // Rain wets what stands in it too.
        if (wall && !hangs && g.sun.w > 0.5) { left.y = max(left.y, g.soak.x * f32((m.meta_.z >> 3u) & 1u) * max(1.0 - edges(m).w / 1.2, 0.0)); }
    }
    if (bare) {
        let k = stained(Seen(color, n, gloss, glow, marked, s.high), left, floor_, ao);
        color = k.color; gloss = k.gloss; glow = k.glow;
    }
    if (kind != 1u && !water && !raw(m)) {
        // On the floor by where it is, up a wall by what has climbed it.
        if (floor_) { let c = (floor(m.at.xy * GRAINS) + 0.5) / GRAINS * CELLS - 0.5; let i = vec2i(floor(c)); q.f = c - floor(c); q.cells = vec4f(pool(i).a, pool(i + vec2i(1, 0)).a, pool(i + vec2i(0, 1)).a, pool(i + vec2i(1, 1)).a); }
        let v = grown(q, select(m.at.xy, vec2f(dot(m.at, w.side), m.at.z), wall), distance(m.at, g.eye.xyz), s.high, color, ao);
        if (v.is) { color = v.color; glow = v.glow; gloss = 0.06; marked = v.marked; }
    }
    var o: Surface;
    o.color = vec4f(color, select(pack_alpha(glow, gloss), pack_marked(1.0, 0.0), marked));
    o.shape = pack_shape(n, dot(m.real - g.eye.xyz, g.fwd.xyz));
    return o;
}

/// `ramp` in lens.rs: 0 blue, through green and yellow, 1 red.
fn asked(k: f32) -> vec3f {
    var s = array<vec3f, 5>(vec3f(0.14, 0.27, 0.75), vec3f(0.12, 0.67, 0.75), vec3f(0.27, 0.82, 0.31), vec3f(1.0, 0.82, 0.16), vec3f(1.0, 0.16, 0.12));
    let u = clamp(k, 0.0, 1.0) * 4.0; let i = min(i32(u), 3);
    return mix(s[i], s[i + 1], u - f32(i));
}
const RIME: vec3f = vec3f(0.2, 0.28, 0.34);
/// What has been left on the floor in a cell: char, frost, damp. `left_here` in pools.rs puts it together.
fn left(a: f32) -> vec3f { let k = u32(a * 255.0 + 0.5); return vec3f(f32(k & 7u) / 7.0, f32((k >> 3u) & 3u) / 3.0, f32((k >> 5u) & 3u) / 3.0); }
/// The page of the leaves and caps that lie thick on a stone: `gem_matter::mat`.
const LOOKS: i32 = 7;
const MAT: i32 = 2 * LOOKS;
/// What grows there, over whatever else there is, by the four cells about it. It takes hold in what is hollow, and where it is thick it goes
/// over what stands out as well. `on`: where on its surface that is; `far`: how far from the eye.
fn grown(q: Quad, on: vec2f, far: f32, high: f32, under: vec3f, ao: f32) -> Lying {
    let cells = q.cells; let f = q.f;
    var o: Lying;
    o.is = false; o.over = 0.0; o.marked = false; o.glow = 0.0; o.gloss = 0.0; o.n = vec3f(0.0, 0.0, 1.0); o.color = under;
    let code = round(cells * 255.0);
    if (all(code < vec4f(7.5))) { return o; }
    let what = max(floor(code / 4.0) - 1.0, vec4f(0.0));
    let near = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y) * step(vec4f(0.5), what);
    let most = max(max(near.x, near.y), max(near.z, near.w));
    let kind = select(select(select(what.w, what.z, near.z >= most), what.y, near.y >= most), what.x, near.x >= most);
    let look = grower(kind, 0); let seen = grower(kind, 1);
    let inside = dot(near, (code - what * 4.0 - 3.0) / 4.0) - mix(0.1, 0.72, high);
    if (inside <= -0.25) { return o; }
    let mat = textureSampleLevel(flat_aux, chunky, (floor(on * GRAINS) + 0.5) / vec2f(textureDimensions(flat_aux)), MAT, log2(max(far / 9.0, 1.0)));
    // Its edge is that of its topmost leaves.
    let stands = inside + 0.5 * (select(mat.g, mat.a, look.a > 0.0) - 0.5);
    if (stands <= 0.0) { return o; }
    o.is = true;
    if (g.wet.x > 0.5 && seen.a > 0.5) { o.color = to_linear(seen.rgb); o.marked = true; return o; }
    let ink = to_linear(look.rgb);
    if (look.a > 0.0) {
        // Caps that shine, on threads that run over the stone between them.
        if (mat.b > 0.02) { o.color = ink * (0.35 + 0.85 * mat.b); o.glow = look.a * mat.b * clamp(inside * 3.0, 0.3, 1.0); }
        else if (mat.a > 0.5) { o.color = mix(ink, vec3f(0.42, 0.4, 0.34), 0.7) * ao * 0.6; }
        else { o.color = under * 0.5 + ink * 0.05 * ao; }
        return o;
    }
    // Leaves: the lowest are nearly black, the topmost catch the light.
    o.color = ink * ao * (0.12 + 1.25 * mat.r * (0.5 + min(inside, 0.8)));
    return o;
}

/// How high the lowest course is, and which of its layers is so many grains in: `lay.rs` has the same.
const LOWEST: f32 = -1.0;
fn band_of(grains: f32) -> i32 { return select(select(select(0, 1, grains >= 1.0), 2, grains >= 6.0), 3, grains >= 18.0); }
/// Where on its page a place is: on a wall that faces `out_` and whose lowest row is at `foot`, and on paving or a ceiling.
fn on_wall(at: vec3f, out_: vec3f, foot: f32) -> vec2f { return vec2f(dot(at.xy, vec2f(out_.y, -out_.x)), foot - at.z) / 8.0; }
fn on_flat(at: vec3f) -> vec2f { return at.xy / 8.0; }
/// What a wall is of so many grains behind its face, by what the place is built of (the layers are the biomes in order).
fn inner(built: i32, uv: vec2f, gx: vec2f, gy: vec2f, grains: f32) -> vec3f { return textureSampleGrad(wall_color, chunky, uv, built + LOOKS * band_of(max(grains, 1.0)), gx, gy).rgb; }

/// What has been done to the wall here. `marks.rs` writes it: a solid tile's red says how cracked it is, its blue which of
/// the rows of holes beside the tile map is its own.
struct Broken { color: vec3f, n: vec3f, whole: f32 }
fn broken(at: vec3f, out_: vec3f, built: i32, gx: vec2f, gy: vec2f, color: vec3f, n: vec3f, paged: bool) -> Broken {
    var o: Broken;
    o.color = color; o.n = n; o.whole = 1.0;
    let t = vec2i(floor(at.xy - out_.xy * 0.5));
    let tile = tile_at(t);
    if (tile.r < 0.5) { return o; }
    let across = vec3f(abs(out_.y), abs(out_.x), 0.0);
    let q = floor(vec2f(dot(at, across), at.z) * GRAINS);
    let p = (q + 0.5) / GRAINS;
    if (tile.r < 0.95 && !paged) {
        // Cracked through: a web of dark lines that widens with every blow, and stones gone from it.
        let worn = clamp((tile.r * 255.0 - 140.0) / 90.0, 0.0, 1.0);
        let bend = vec2f(noise(p * 3.1), noise(p.yx * 3.7 + 9.0)) * 0.5;
        let line = min(abs(noise(p * vec2f(2.3, 1.7) + bend + 3.0) - 0.5), abs(noise(p * vec2f(1.5, 2.6) - bend + 17.0) - 0.5) + 0.012);
        let wide = 0.03 + 0.05 * worn;
        let gone = noise(q * 0.23 + 31.0) - (0.84 - 0.3 * worn);
        if (line < wide || gone > 0.0) { o.color = color * 0.14; o.whole = 0.0; }
        else if (line < wide + 0.035 || gone > -0.05) { o.color = color * 1.45 + vec3f(0.006); }
    }
    let row = i32(round(tile.b * 255.0)) - 1;
    if (row < 0) { return o; }
    let own = vec2i(MAP + (row % 24) * 16, i32(CELLS) * MAP + 1 + row / 24);
    let side = select(select(1, 3, out_.y < 0.0), select(0, 2, out_.x < 0.0), abs(out_.x) > 0.5);
    let along = p.x - select(f32(t.x), f32(t.y), abs(out_.x) > 0.5);
    // It breaks along the line that `lay::rough` has for it, which stands in every layer behind a face.
    let uv = on_wall(at, out_, LOWEST);
    let rough = textureSampleLevel(wall_aux, chunky, uv, built + LOOKS, 0.0).b - 0.5;
    // The deepest of the holes it is in.
    var deep = -1.0; var off = vec2f(0.0); var grains = 0.0; var half = 1.0;
    for (var i = 0; i < 16; i++) {
        let c = textureLoad(ground, own + vec2i(i, 0), 0);
        if (c.b == 0.0) { break; }
        if (i32(c.a * 255.0 + 0.5) / 64 != side) { continue; }
        let d = (vec2f(along, p.y) - vec2f(c.r, c.g * 8.0 - 1.0)) / (c.b * 0.5);
        let e = 1.0 - length(d) + rough * 0.9;
        if (e > deep) { deep = e; off = d; half = c.b * 0.5 * GRAINS; }
        if (e > 0.0) { grains = max(grains, min(ceil(sqrt(min(e, 1.0)) * c.b * GRAINS), 12.0)); }
    }
    if (deep <= -0.12) { return o; }
    // Inside it is what lies there. On its lip and on what came loose the stone is fresh.
    let on = off.y < -0.3 && hash(floor(q / vec2f(2.0, 1.0)) + 71.0) > 0.45 + 0.5 * (off.y + 1.0);
    let in_ = inner(built, uv, gx, gy, select(grains, 1.0, on || deep <= 0.0));
    if (deep <= 0.0) { o.color = mix(color * 1.2, in_, 0.3); o.whole = 0.4; return o; }
    o.whole = 0.0;
    if (on) { o.color = in_ * (0.55 + 0.5 * hash(q + 13.0)); o.n = normalize(out_ + vec3f(0.0, 0.0, 1.2)); return o; }
    // The light comes from above and before it. How far below its upper rim a grain lies, and how far over its lower one: what
    // is further in than it is below the rim has no light, and the ledge at the bottom has most of it.
    let rim = sqrt(max(1.0 - off.x * off.x, 0.0));
    let below = (rim - off.y) * half; let over = (rim + off.y) * half;
    var lit = 0.4;
    if (below < grains * 0.4) { lit = 0.04; } else if (below < grains * 0.85) { lit = 0.12; } else if (grains > 5.0) { lit = 0.22; }
    if (below > grains * 0.6) { if (over < 2.2) { lit = 1.4; } else if (over < 3.6) { lit = 0.5; } }
    o.color = in_ * lit;
    // Its floor faces out of the wall; only its sides lean, so that no middle stands out round.
    o.n = normalize(out_ - (across * off.x + vec3f(0.0, 0.0, off.y)) * select(0.9, 0.25, off.y < 0.0) * smoothstep(0.55, 0.9, length(off)));
    return o;
}

/// How to look at a texture whose place moves by these many texels from one pixel to the next. A surface seen edge-on is
/// squeezed one way only. Picking the detail by the squeezed way blurs it, by the other it breaks into streaks; so it is
/// picked by the other, and looked at a few times along the squeezed one. Where texels are bigger than pixels, once: they
/// stay hard squares.
struct Look { along: vec2f, fine: f32, looks: i32 }
fn squeeze(dx: vec2f, dy: vec2f) -> Look {
    let lx = length(dx); let ly = length(dy);
    let most = max(lx, ly); let least = min(lx, ly);
    var o: Look;
    o.along = select(dy, dx, lx > ly);
    o.looks = clamp(i32(ceil(most / max(least, 1.0) - 0.25)), 1, 6);
    o.fine = max(least, most / f32(o.looks) * 0.7) * 0.76;
    return o;
}

/// What lies on the floor here. `over`: how wholly it covers; where nothing lies, how damp the stone beside it is.
struct Lying { is: bool, color: vec3f, n: vec3f, glow: f32, gloss: f32, over: f32, marked: bool, left: vec3f }
const POOL_WATER: f32 = 12.0; // Stuff::Water plus one, as stored by pools::lies
const GRAINS: f32 = 24.0; // to a tile
fn pool(c: vec2i) -> vec4f { return textureLoad(ground, clamp(c, vec2i(0), vec2i(i32(CELLS) * MAP - 1)), 0) * vec4f(255.0, 1.0, 1.0, 1.0); }
fn name_of(stuff: f32, k: i32) -> vec4f { return textureLoad(ground, vec2i(i32(stuff - 0.5) * 3 + k, i32(CELLS) * MAP), 0); }

const POCKET_AT: i32 = 2033; // `POCKETS` in gpu.rs
const POCKET_GRAINS: i32 = 6;
fn pocket_bits(i: i32) -> vec4u {
    let wide = i32(CELLS) * MAP;
    return vec4u(round(textureLoad(ground, vec2i(i % wide, POCKET_AT + i / wide), 0) * 255.0));
}
/// Two six-byte masks use three texels. The mask is in world grain order, independent of the paving page's resolution.
fn pocket_at(index: i32, grain: i32) -> vec2f {
    let pair = index / 2 * 3;
    let first = index % 2 == 0;
    let a = pocket_bits(pair + select(1, 0, first));
    let b = pocket_bits(pair + select(2, 1, first));
    let low = select(vec4u(a.b, a.a, b.r, b.g), a, first);
    let high = select(b.ba, b.rg, first);
    var wet = false;
    if (grain < 32) { wet = ((low[grain / 8] >> u32(grain % 8)) & 1u) != 0u; }
    else { wet = ((high.x >> u32(grain - 32)) & 1u) != 0u; }
    let stuff = (high.x >> 4u) | ((high.y & 3u) << 4u);
    let depth = f32(high.y >> 2u) / 12.0;
    return select(vec2f(0.0), vec2f(f32(stuff), depth), wet);
}

/// The same of what grows, which is counted by itself.
const GROWERS: i32 = 384;
fn grower(which: f32, k: i32) -> vec4f { return textureLoad(ground, vec2i(GROWERS + i32(which - 0.5) * 2 + k, i32(CELLS) * MAP), 0); }

/// Stripes for what is slick, broken ones if it carries a charge as well, dots for what carries a charge, a mesh for what sets fire, squares for what eats and bars for what bears a foot.
fn weave(q: vec2f, how: f32) -> bool {
    let k = i32(how * 255.0 / 36.0 + 0.5); let p = vec2i(q);
    if (k == 1) { return (p.x + p.y) % 6 < 2; }
    if (k == 2) { return p.x % 6 < 2 && (p.y + (p.x / 6 % 2) * 3) % 6 < 2; }
    if (k == 3) { return p.x % 7 < 2 || p.y % 7 < 2; }
    if (k == 5) { return p.y % 6 < 2; }
    if (k == 6) { return (p.x * p.x + p.y * p.y) % 9 < 3; }
    if (k == 7) { return (p.x + p.y) % 6 < 2 && p.x % 6 < 4; }
    return k == 4 && (p.x / 4 + p.y / 4) % 2 == 0;
}

fn frozen(stuff: f32) -> f32 { if (stuff < 0.5) { return 0.0; } return step(0.5, name_of(stuff, 1).b); }

/// `noise` in a solid, for what is cut at any slope: on a steep side it is no longer drawn out than on a level one.
fn solid(p: vec3f) -> f32 { let k = floor(p.z); return mix(noise(p.xy + k * 17.3), noise(p.xy + (k + 1.0) * 17.3), smoothstep(0.0, 1.0, p.z - k)); }

fn lying(at: vec3f, lean: vec2f, water: bool, floor_: vec3f, ao: f32) -> Lying {
    var o: Lying;
    o.is = false; o.over = 0.0; o.marked = false; o.glow = 0.0; o.gloss = 0.0; o.n = vec3f(0.0, 0.0, 1.0); o.color = floor_;
    let q = floor(at.xy * GRAINS); let high = floor(at.z * GRAINS);
    let c = (q + 0.5) / GRAINS * CELLS - 0.5;
    let i = vec2i(floor(c)); let f = c - floor(c);
    let a = pool(i); let b = pool(i + vec2i(1, 0)); let d = pool(i + vec2i(0, 1)); let e = pool(i + vec2i(1, 1));
    var what = round(vec4f(a.r, b.r, d.r, e.r));
    var deep = vec4f(a.g, b.g, d.g, e.g);
    var struck = step(vec4f(0.5), vec4f(a.b, b.b, d.b, e.b));
    var near = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    let tagged = what >= vec4f(128.0);
    var pocket_wet = false;
    if (any(tagged)) {
        let cell = vec2i(floor((q + 0.5) / f32(POCKET_GRAINS)));
        let offset = cell - i;
        let own = offset.x + 2 * offset.y;
        if (tagged[own] && !water) {
            let k = vec2i(q) - cell * POCKET_GRAINS;
            let exact = pocket_at(i32(what[own]) - 128 + i32(round(deep[own] * 255.0)) * 128, k.y * POCKET_GRAINS + k.x);
            pocket_wet = exact.x > 0.5;
            struck = vec4f(select(0.0, struck[own], pocket_wet), 0.0, 0.0, 0.0);
            what = vec4f(exact.x, 0.0, 0.0, 0.0);
            deep = vec4f(exact.y, 0.0, 0.0, 0.0);
            near = vec4f(1.0, 0.0, 0.0, 0.0);
        } else {
            // A pocket never tints the intact surface in the next cell.
            what = select(what, vec4f(0.0), tagged);
            struck = select(struck, vec4f(0.0), tagged);
        }
    }
    o.left = mix(mix(left(a.b), left(b.b), f.x), mix(left(d.b), left(e.b), f.x), f.y);
    // On standing water nothing lies but what is frozen.
    if (water) { what *= vec4f(frozen(what.x), frozen(what.y), frozen(what.z), frozen(what.w)); }
    // What is missing to the next depth, of twelve, is how full of water a heap is, in fifteenths.
    let soaked = clamp((floor(ceil(deep * 12.0 - 0.02) * 21.25) - deep * 255.0) / 15.0, vec4f(0.0), vec4f(1.0));
    let still = g.wet.z > 0.5; let plain = g.wet.w >= 1.5; let even = still || g.wet.w - select(0.0, 2.0, plain) > 0.5;
    let time = select(g.eye.w, 0.0, still);
    let charge = dot(near, struck) * step(0.45, dot(near, struck)) * (1.0 - smoothstep(0.12, 0.32, g.wet.y));
    if (any(what > vec4f(0.5))) {
        // Whichever stuff there is most of round here, and how much: cells of one stuff run together, two never mix.
        let have = near * step(vec4f(0.5), what) * (0.6 + 0.4 * deep);
        let sums = vec4f(dot(have, vec4f(what == vec4f(what.x))), dot(have, vec4f(what == vec4f(what.y))), dot(have, vec4f(what == vec4f(what.z))), dot(have, vec4f(what == vec4f(what.w))));
        var best = what.x; var much = sums.x;
        if (sums.y > much) { best = what.y; much = sums.y; }
        if (sums.z > much) { best = what.z; much = sums.z; }
        if (sums.w > much) { best = what.w; much = sums.w; }
        let all = have.x + have.y + have.z + have.w;
        let rough = (noise(q * 0.21) - 0.5) * 0.34 + (hash(q) - 0.5) * 0.12;
        let inside = select(all - 0.4 - rough, 0.35, pocket_wet);
        if (inside <= 0.0) { o.over = smoothstep(-0.2, -0.02, inside); o.over = floor(o.over * 2.0 + 0.5) / 2.0; }
        else {
            let look = name_of(best, 0); let more = name_of(best, 1); let seen = name_of(best, 2);
            let depth = clamp(dot(have, deep) / max(all, 0.01), 0.0, 1.0) * smoothstep(0.0, 0.35, inside);
            let dots = bayer(vec2i(q));
            let ink = to_linear(look.rgb);
            o.is = true;
            o.gloss = more.r;
            // Thin, the stone shows through it, wet and dark; deep, it is itself.
            o.over = 0.5 + 0.45 * floor(depth * 4.0 + dots) / 4.0;
            let thin = more.r > 0.5; let ice = more.b > 0.5; let metal = more.r > 0.97;
            let wave = q / GRAINS * vec2f(3.1, 4.3);
            // Water that stands in a heap to the top stirs as well.
            let drift = select(0.0, time * 0.5, thin || more.a > 0.0);
            let puddle = best == POOL_WATER;
            var h = 0.0; var stirs = vec2f(0.0);
            if (puddle) {
                let v = waves(at.xy);
                o.n = v.xyz; h = v.w;
            } else {
                h = ripple(wave, drift);
                stirs = h - vec2f(ripple(wave + vec2f(0.13, 0.0), drift), ripple(wave + vec2f(0.0, 0.13), drift));
                o.n = normalize(vec3f(stirs, select(1.6, 5.0, thin)));
            }
            // Noise is long written out, so each kind asks the same one, at places of its own.
            let mottle = noise(select(select(q * 0.17 + 3.0, q * vec2f(0.07, 0.19) + o.n.xy * 5.0, metal), q * 0.12 + 5.0, ice));
            o.color = mix(floor_ * 0.4, ink * ao * select(0.8, 0.62, thin) * (0.8 + 0.4 * mottle), o.over);
            // Where it heaves it catches what light there is, in short broken lines.
            let line = abs(fract(h * 2.6) - 0.5);
            let short = thin && !puddle && line < 0.07;
            var glint = 0.0;
            if (ice || short) { glint = noise(select(q * 0.3 - drift, q * 0.09, ice)); }
            if ((short && glint > 0.56) || (puddle && h > 0.78 && length(o.n.xy) > 0.025)) { o.color = o.color * 1.6 + vec3f(0.03) * o.gloss; }
            if (ice) {
                // Ice: level, still, clouded in patches, and cracked in long lines.
                o.n = normalize(vec3f(glint - 0.5, noise(q * 0.09 + 31.0) - 0.5, 9.0));
                let cloud = floor((0.35 + 0.5 * mottle + 0.1 * dots) * 5.0) / 5.0;
                o.color = mix(floor_ * vec3f(0.5, 0.62, 0.7), ink * ao * 0.6, cloud * o.over);
                let bent = q + 9.0 * vec2f(noise(q * 0.07), noise(q * 0.07 + 17.0));
                if (abs(noise(bent * 0.11 + 3.0) - 0.5) < 0.02) { o.color = mix(o.color, ink * 1.1 * ao, 0.7); }
            }
            if (metal) {
                // Metal that runs: nothing is seen through it, and what stands about the room lies in it in bent bands, light and dark.
                let bent = floor(smoothstep(0.3, 0.7, mottle) * 4.0 + dots * 0.6) / 4.0;
                o.over = 1.0;
                o.color = ink * vec3f(0.86, 0.95, 1.08) * ao * (0.07 + 0.55 * bent * bent);
                o.n = normalize(vec3f(o.n.xy * 1.5, 1.0));
            }
            if (more.a > 0.0) {
                // It heaps: grain by grain, and none of the floor to be seen through it.
                let r = hash3(floor(vec3f(q, high) / round(more.a * 3.1875)) + 5.0);
                o.over = 1.0;
                o.color = ink * ao * (0.6 + 0.6 * r);
                o.n = normalize(vec3f(lean + fract(r * vec2f(7.0, 31.0)) - 0.5, 1.4));
                if (more.a > 0.97) {
                    // Lumps with dark folds between them, each lit on its own side, and their dust thinning out over the floor.
                    let l = vec3f(q, high) * 0.42 + 11.0; let b = solid(l);
                    o.color *= 0.2 + 0.5 * smoothstep(0.22, 0.72, b);
                    o.n = normalize(vec3f(lean + 5.0 * (b - vec2f(solid(l + vec3f(0.42, 0.0, 0.0)), solid(l + vec3f(0.0, 0.42, 0.0)))), 1.2));
                    o.over = step(dots, inside * 5.0);
                } else {
                    // Damp it is dark, and where water stands in it to the top that shines between the grains.
                    let wet = dot(near * step(vec4f(0.5), what), soaked) / max(dot(near, step(vec4f(0.5), what)), 0.01);
                    o.color *= 1.0 - 0.5 * smoothstep(0.02, 0.3, wet);
                    // At its thin edge there is too little of it for that, and it ends as dry sand does.
                    let film = smoothstep(0.75, 0.95, wet) * smoothstep(0.12, 0.35, dot(near, deep * step(vec4f(0.5), what)));
                    o.color = mix(o.color, o.color * 0.75 + vec3f(0.006, 0.01, 0.012), film);
                    o.n = normalize(mix(o.n, vec3f(lean + 0.3 * stirs, 1.4), film * 0.8));
                    o.gloss = max(o.gloss, film);
                }
            }
            // It stands a little proud of the stone: a lip that catches the light, and a dark line under it.
            else if (inside < 0.05) { o.color *= 0.62; } else if (inside < 0.11) { o.color = o.color * 1.5 + vec3f(0.012); }
            if (look.a > 0.0) {
                // Light of its own, from under a skin that breaks and closes. It cools from the edges in.
                let crust = noise(q * 0.16 + vec2f(time * 0.16, -time * 0.1)) * 0.7 + noise(q * 0.43 - vec2f(time * 0.2, 0.0)) * 0.3;
                let hot = floor(clamp((depth * 0.85 + 0.1 - crust) * 2.6, 0.0, 1.0) * 4.0 + dots * 0.8) / 4.0;
                let skin = select(ink * 0.5, vec3f(0.05, 0.022, 0.018), look.a > 0.5);
                o.color = mix(skin, mix(ink, vec3f(1.0, 0.62, 0.12) * max(ink.r, ink.g), hot * hot * 0.55 * step(0.5, look.a)), hot);
                o.glow = look.a * (0.06 + 0.38 * hot);
            }
            // What it does, as a pattern: for eyes that cannot go by the colour.
            let told = weave(q, more.g);
            if (g.wet.x > 0.5 && seen.a > 0.5) { o.color = to_linear(seen.rgb) * select(1.0, 0.35, told && seen.a > 0.9); o.marked = true; return o; }
            if (plain && told) { o.color = mix(o.color, select(vec3f(0.0), vec3f(0.5), max(o.color.r, max(o.color.g, o.color.b)) < 0.18), select(0.6, 0.97, look.a > 0.0)); o.glow = 0.0; }
        }
    }
    if (charge > 0.0) {
        // Threads that jump from place to place, twenty times a second, over a wash that dies away. They stay where they are
        // for whoever has asked for no flicker.
        let hop = select(floor(time * 22.0) * 7.31, 7.31, even);
        let r = abs(noise(q * 0.115 + hop) - 0.5) + 0.35 * abs(noise(q * 0.31 - hop) - 0.5);
        let thread = select(select(0.0, 0.45, r < 0.085), 1.0, r < 0.04);
        o.is = true; o.over = 1.0; o.gloss = 0.0;
        o.color = mix(o.color, vec3f(0.19, 0.87, 0.7), max(thread, 0.22 * charge));
        o.glow = max(o.glow, max(thread, 0.16) * charge);
    }
    return o;
}
