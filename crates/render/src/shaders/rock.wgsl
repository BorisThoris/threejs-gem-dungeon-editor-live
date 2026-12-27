// Rock nobody squared: the walls, roof and ground of caves. What is there `rock` in core tells, lump by lump, and `fields` wrote it down: a
// strip of the page to every face, and `ends` of its slab says where that is, as with the faces of open country (land.wgsl).

/// A cave has a program of its own, made before the first floor with one is shown: it would not fit into that of what is built.
@fragment fn fs_cave(m: Mid) -> Surface {
    let kind = m.meta_.x & 15u; let by = m.meta_.z;
    let wall = kind >= 2u && kind <= 5u; let water = kind == 6u;
    let w = way_of(kind); let e = edges(m); let ao = dark(by, wall, e);
    // Holes in it have a page, and that has to know here how it is squeezed.
    let uv = on_wall(m.at, w.out_, LOWEST); let size = vec2f(textureDimensions(wall_color));
    let fine = squeeze(dpdx(uv) * size, dpdy(uv) * size).fine;
    let facing = select(faces(m.real), normalize(vec3f(m.lean, 1.0)), kind == 0u);
    // Rows go up a wall and south on whatever lies.
    let flat = select(m.uv, m.uv * m.size + fract(m.at.xy - m.uv * m.size + 0.0001), !wall && any(m.size < vec2f(1.0)));
    let at = vec2f(flat.x, select(flat.y, m.at.z, wall)) * LUMPS;
    let seen = squeeze(dpdx(at), dpdy(at));
    let strip = round(m.ends * 255.0); let first = vec2f(strip.x * LUMPS, strip.y + 256.0 * strip.z - 1024.0);
    let on = lumps_at(first + at, vec2f(first.x + 0.5, 0.0), vec2f(first.x + LUMPS - 0.5, 9999.0), seen, 4u, m.at.xy);
    var s = Seen(on.color, normalize(facing + abs(w.side) * on.lean.x + select(vec3f(0.0, on.lean.y, 0.0), vec3f(0.0, 0.0, on.lean.y), wall)), 0.05, 0.0, false, clamp(0.5 + on.high * 0.03, 0.0, 1.0));
    // Where grains have been taken out, the surviving slabs already give the wall its shape.
    if (wall && (by & 64u) == 0u) { let k = broken(m.at, w.out_, 1, vec2f(fine / size.x, 0.0), vec2f(0.0, fine / size.y), s.color, s.n, false); s.color = k.color; s.n = k.n; s.gloss *= k.whole; }
    if (kind == 1u) { s.color *= 0.8; }
    if (water) { s = basin(m, on.color, on.high / LUMPS, lap(by, e), ao); }
    else { s.color *= ao; }
    return covered(m, wall, w, ao, s);
}
