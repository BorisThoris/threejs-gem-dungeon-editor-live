// The floor itself: walls, paving, ceilings and water, one instance per rectangle, built once.
struct In {
    @location(0) pos: vec4f, @location(1) size: vec2f, // w: height of the ground the wall stands on
    @location(2) meta_: vec4u, // kind (0 floor, 1 ceiling, 2..5 wall facing east, south, west, north, 6 water) + 16 for a wall in standing water + 32 for a layer of wood, layer, neighbours
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) uv: vec2f,
    @location(2) @interpolate(flat, either) meta_: vec4u, @location(3) @interpolate(flat, either) size: vec2f, @location(4) @interpolate(flat, either) base: f32,
}
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    let c = corner(i);
    var at = v.pos.xyz;
    let e = g.eye.xyz - at;
    // Seen from behind: nothing to draw.
    var away = false;
    switch v.meta_.x & 15u {
        case 0u, 6u: { away = e.z < 0.0; } case 1u: { away = e.z > 0.0; }
        case 2u: { away = e.x < 0.0; } case 3u: { away = e.y < 0.0; }
        case 4u: { away = e.x > 0.0; } default: { away = e.y > 0.0; }
    }
    switch v.meta_.x & 15u {
        case 2u, 4u: { at.y += c.x * v.size.x; at.z += (1.0 - c.y) * v.size.y; }
        case 3u, 5u: { at.x += c.x * v.size.x; at.z += (1.0 - c.y) * v.size.y; }
        default: { at.x += c.x * v.size.x; at.y += c.y * v.size.y; }
    }
    var o: Mid;
    o.clip = place(at); o.at = at; o.uv = c; o.meta_ = v.meta_; o.size = v.size; o.base = v.pos.w;
    if (away) { o.clip = vec4f(0.0, 0.0, 0.0, 1.0); }
    return o;
}
/// Whether its layer is of wood, and so how it burns.
fn of_wood(kind: u32) -> bool { return (kind & 32u) != 0u; }
/// Dark gathers where surfaces meet.
fn nook(d: f32, depth: f32) -> f32 { return mix(depth, 1.0, smoothstep(0.0, 0.6, d)); }
fn ripple(p: vec2f, t: f32) -> f32 { return noise(p + vec2f(t * 0.7, t * 0.2)) + noise(p * 1.9 - vec2f(t * 0.5, t * 0.6)) * 0.5; }

@fragment fn fs(m: Mid) -> Surface {
    let kind = m.meta_.x & 15u; let by = m.meta_.z; let time = select(g.eye.w, 0.0, g.wet.z > 0.5);
    let layer = i32(m.meta_.y & 15u); // a land has other things in that byte, and no use for this
    let wall = kind >= 2u && kind <= 5u; let wooden = of_wood(m.meta_.x);
    // Outwards, and to the right as someone facing the surface sees it.
    var out_ = vec3f(0.0, 0.0, 1.0); var side = vec3f(1.0, 0.0, 0.0); var top = vec3f(0.0, -1.0, 0.0);
    if (kind == 1u) { out_ = vec3f(0.0, 0.0, -1.0); }
    if (wall) {
        let a = f32(kind - 2u);
        out_ = vec3f(select(0.0, 1.0 - a, a == 0.0 || a == 2.0), select(0.0, 2.0 - a, a == 1.0 || a == 3.0), 0.0);
        side = vec3f(out_.y, -out_.x, 0.0); top = vec3f(0.0, 0.0, 1.0);
    }
    var at = m.at;
    let water = kind == 6u;
    if (water) { at = at + vec3f(noise(at.xy * 2.0 + time * 0.4) - 0.5, noise(at.yx * 2.3 - time * 0.33) - 0.5, 0.0) * 0.2; }
    let flat_uv = vec2f(at.x, at.y) / 8.0;
    let wall_uv = vec2f(dot(at, side) / 8.0, -(at.z - m.base) * PPU / f32(textureDimensions(wall_color).y));
    let size = select(vec2f(textureDimensions(flat_color)), vec2f(textureDimensions(wall_color)), wall);
    let uv = select(flat_uv, wall_uv, wall);
    // Derivatives of both, whatever the kind: they must not depend on a branch.
    let s = squeeze(select(dpdx(flat_uv), dpdx(wall_uv), wall) * size, select(dpdy(flat_uv), dpdy(wall_uv), wall) * size);
    let gx = vec2f(s.fine / size.x, 0.0); let gy = vec2f(0.0, s.fine / size.y);
    var color = vec3f(0.0); var aux = vec4f(0.0);
    let wild = m.meta_.w > 127u;
    for (var k = 0; k < select(s.looks, 0, wild); k++) {
        let q = uv + s.along / size * ((f32(k) + 0.5) / f32(s.looks) - 0.5);
        if (wall) { color += textureSampleGrad(wall_color, chunky, q, layer, gx, gy).rgb; aux += textureSampleGrad(wall_aux, chunky, q, layer, gx, gy); }
        else { color += textureSampleGrad(flat_color, chunky, q, layer, gx, gy).rgb; aux += textureSampleGrad(flat_aux, chunky, q, layer, gx, gy); }
    }
    if (wild) { aux = vec4f(0.5, 0.5, 0.0, 0.0); let k = f32(s.looks) ; color = lies(earth(m, wall, vec2f(dot(m.at, side), m.at.z), kind == 1u), m.at, select(1.0, 0.4, wall)).rgb * k; aux *= k; }
    color /= f32(s.looks); aux /= f32(s.looks);
    var t = vec3f(aux.rg * 2.0 - 1.0, 0.0);
    t.z = sqrt(max(1.0 - dot(t.xy, t.xy), 0.0));
    var n = normalize(side * t.x + top * t.y + out_ * t.z);
    var glow = aux.a; var gloss = 0.06;
    if (wild) {
        gloss = 0.0;
        // A hillside takes the light as one, however it is cut.
        if (kind == 1u) { let q = floor(m.at.xy * 3.0); n = normalize(vec3f(hash(q) - 0.5, hash(q + 9.0) - 0.5, -1.2)); }
        else if (!wall) { let b = u32(m.base); n = normalize(vec3f((f32(b / 128u) - 64.0) / 63.0, (f32(b % 128u) - 64.0) / 63.0, 1.0)); }
        else {
            if (m.size.y < 0.35) { n = normalize(out_ * 0.25 + vec3f(0.0, 0.0, 1.0)); }
            else { let q = floor(vec2f(dot(m.at, side), m.at.z) * vec2f(3.0, 4.0)); n = normalize(out_ + side * (hash(q) - 0.5) * 0.7 + top * (hash(q + 9.0) - 0.4) * 0.7); }
        }
    }

    // Big soft patches of wear, so an eight-tile pattern never reads as one.
    color *= 0.82 + 0.36 * noise(select(m.at.xy, vec2f(dot(m.at, side), m.at.z), wall) * 0.6 + 7.0);
    let l = m.uv.x * m.size.x; let r = (1.0 - m.uv.x) * m.size.x; let u = m.uv.y * m.size.y; let d = (1.0 - m.uv.y) * m.size.y;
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
    } else {
        // Damp climbs from the floor.
        if (!wild) { color *= mix(0.72, 1.0, smoothstep(0.0, 0.7, d)); }
        // Earth and rock are stone inside.
        let k = broken(m.at, out_, m.base, select(layer, 1, wild), color, n);
        color = k.color; n = k.n; glow = glow * k.whole + k.glow; gloss = max(gloss * k.whole, k.gloss);
    }
    if (kind == 1u) { color *= 0.8; }
    if (wall || kind == 1u) {
        // Soot climbs the wall over whatever burnt at its foot, and spreads on the ceiling above.
        let p = floor(select(m.at.xy, vec2f(dot(m.at, side), m.at.z), wall) * GRAINS);
        let left = left_at(m.at.xy + out_.xy * 0.12);
        // How far up from the ground: what stands on a pillar has its own foot high over it.
        let up = m.at.z - m.base;
        let high = select(0.72, 1.25 - 0.62 * up, wall);
        let soot = steps(left.x * high - 0.12 - 0.5 * (noise(p * vec2f(0.19, select(0.19, 0.07, wall))) - 0.3), bayer(vec2i(p)));
        color *= mix(vec3f(1.0), vec3f(0.16, 0.13, 0.15), soot); gloss *= 1.0 - soot; glow *= 1.0 - soot;
        if (wall && wooden && up < 1.4 && left.x > 0.0) {
            let char_ = steps(left.x * 1.5 - 0.75 * up - 0.5 * noise(p * 0.21), bayer(vec2i(p)));
            let k = charred(p.yx, left.x); color = mix(color, k.rgb, char_); gloss = max(gloss, k.a * char_);
        }
        if (wall && up < 0.8) {
            // Whatever is wet at its foot draws up into it: dark, ragged, and it shines.
            var foot = max(left.z, f32((m.meta_.x >> 4u) & 1u));
            let lies = pool(vec2i(floor((m.at.xy + out_.xy * 0.12) * CELLS))).r;
            if (lies > 0.5) { let how = name_of(lies, 1); if (how.r > 0.6 && how.b < 0.5) { foot = 1.0; } }
            if (foot > 0.0) {
                let damp = steps(foot * (1.0 - up / 0.62) + 0.12 - 0.5 * noise(vec2f(p.x * 0.23, p.y * 0.11)), bayer(vec2i(p)));
                color *= 1.0 - 0.45 * damp; gloss = max(gloss, 0.42 * damp);
            }
        }
        if (wall && left.y > 0.0) {
            let k = left.y * (1.0 - smoothstep(0.1, 0.55, up)) - 0.55 * noise(p * 0.4) - 0.12;
            if (k > 0.0) { color = mix(color, RIME * ao, 0.55); }
        }
    }
    color *= ao;
    if (water) {
        let q = floor(m.at.xy * PPU) / PPU * vec2f(2.1, 2.9);
        let e = 0.15;
        let h0 = ripple(q, time);
        n = normalize(vec3f((h0 - ripple(q + vec2f(e, 0.0), time)) * 0.9, (h0 - ripple(q + vec2f(0.0, e), time)) * 0.9, 1.0));
        color = color * vec3f(0.16, 0.3, 0.36) + vec3f(0.001, 0.005, 0.007);
        // Foam where it laps at an edge.
        let lap = min(min(select(9.0, l, (by & 1u) != 0u), select(9.0, r, (by & 2u) != 0u)), min(select(9.0, u, (by & 4u) != 0u), select(9.0, d, (by & 8u) != 0u)));
        if (lap < 0.05 + 0.06 * noise(q * 2.0 + time * 0.5)) { color = color * 2.0 + vec3f(0.03, 0.05, 0.05); }
        gloss = 1.0; glow = 0.0;
        // Out of doors there is no kerb: sand runs out under it, further here than there, and is dark where it is wet.
        if (g.sun.w > 0.5) {
            let p = floor(m.at.xy * 16.0);
            let cut = vec4f(length(vec2f(l, u)), length(vec2f(r, u)), length(vec2f(l, d)), length(vec2f(r, d)));
            let near = min(lap, min(min(select(9.0, cut.x, (by & 16u) != 0u), select(9.0, cut.y, (by & 32u) != 0u)), min(select(9.0, cut.z, (by & 64u) != 0u), select(9.0, cut.w, (by & 128u) != 0u))));
            let reach = 0.1 + 0.75 * noise(p * 0.09 + 3.0) + 0.12 * (hash(p) - 0.5) + 0.03 * sin(time * 0.8);
            if (near < reach) {
                let dry = clamp((reach - near) * 3.0, 0.0, 1.0);
                color = mix(vec3f(0.23, 0.17, 0.09), vec3f(0.5, 0.41, 0.25), 0.35 + 0.4 * hash(p)) * mix(0.42, 1.0, floor(dry * 4.0) / 4.0) * ao;
                gloss = 0.3 * (1.0 - dry); n = vec3f(0.0, 0.0, 1.0);
            }
        }
    }
    var marked = false;
    if (!wall && kind != 1u) {
        let l = lying(m.at.xy, water, color, ao);
        if (l.is) {
            color = l.color; glow = l.glow; gloss = max(l.gloss, 0.06); n = normalize(mix(n, l.n, l.over)); marked = l.marked;
        } else {
            color *= 1.0 - 0.38 * l.over;
            if (!water) {
                let p = floor(m.at.xy * GRAINS); let dots = bayer(vec2i(p));
                let rough = noise(p * 0.21) * 0.7 + hash(p) * 0.3;
                // Wet a while ago: darker, and it still shines.
                let damp = steps(l.left.z * 1.25 - 0.45 * rough, dots);
                color *= 1.0 - 0.42 * damp; gloss = max(gloss, 0.42 * damp);
                // Burnt: black in the middle, ragged at the edge, with the grey of ash in the cracks of it.
                let char_ = steps(l.left.x * 1.9 - 0.85 * noise(p * 0.21) - 0.15 * hash(p), dots);
                let ash = select(0.0, 0.022, hash(p + 3.0) > 0.93) * ao;
                if (wooden) {
                    // Wood browns first, a good way round.
                    color *= mix(vec3f(1.0), vec3f(0.5, 0.36, 0.27), steps(l.left.x * 3.2 - 0.9 * noise(p * 0.21) - 0.1, dots));
                    let k = charred(p, l.left.x); color = mix(color, k.rgb * ao, char_); gloss = mix(gloss, k.a, char_);
                } else { color = mix(color, color * vec3f(0.11, 0.09, 0.115) + ash, char_); gloss *= 1.0 - char_; }
                glow *= 1.0 - char_;
                // Frost: needles that run out from the cold, thinner the further they get.
                if (l.left.y > 0.0) {
                    let bent = p + 7.0 * vec2f(noise(p * 0.13), noise(p * 0.13 + 11.0));
                    let needle = min(abs(fract((bent.x + bent.y) * 0.11) - 0.5), abs(fract((bent.x - bent.y) * 0.13) - 0.5));
                    if (needle < 0.2 * l.left.y - 0.12 * rough || l.left.y - 0.7 * rough > 0.62) { color = mix(color, RIME * ao, 0.25 + 0.4 * l.left.y); gloss = max(gloss, 0.2); }
                }
            }
        }
    }
    if (kind != 1u && !water) {
        // On the floor by where it is, up a wall by what grows at its foot, as high as that is thick.
        var v = grown(m.at.xy, m.at.xy, 0.0, color, ao);
        if (wall) { v = grown(m.at.xy + out_.xy * 0.13, vec2f(dot(m.at, side), m.at.z), 0.1 + 0.36 * max(m.at.z - m.base, 0.0), color, ao); }
        if (v.is) { color = v.color; glow = v.glow; gloss = 0.06; n = normalize(n + (side * v.n.x + top * v.n.y) * 0.9); marked = v.marked; }
    }
    var o: Surface;
    o.color = vec4f(color, select(pack_alpha(glow, gloss), pack_marked(1.0, 0.0), marked));
    o.shape = pack_shape(n, dot(m.at - g.eye.xyz, g.fwd.xyz));
    return o;
}

/// Wood that has burnt: it shrinks into black scales with a sheen, and the ash stays white in the cracks between them, the
/// more of it the longer it burnt. `q`: which grain, x along the wood.
fn charred(q: vec2f, much: f32) -> vec4f {
    let bent = q + floor(3.0 * vec2f(noise(q * 0.09 + 4.0), noise(q * 0.09 + 23.0)));
    let row = floor(bent.y / 4.0); let x = bent.x + floor(6.0 * hash(vec2f(row, 2.0)));
    let scale = vec2f(floor(x / 6.0), row); let i = vec2f(x, bent.y) - scale * vec2f(6.0, 4.0);
    // It cracks across the grain most of all, and that is where the ash stays.
    let cross_ = i.x < 1.0 && hash(scale + 30.0) > 0.25;
    if (cross_ || (i.y < 1.0 && hash(vec2f(floor(scale.x / 2.0), row) + 50.0) > 0.35)) {
        let ash = hash(scale + 9.0) * 0.65 + hash(q) * 0.35 < much * select(0.42, 0.72, cross_) - 0.08;
        return vec4f(select(vec3f(0.005), vec3f(0.25, 0.235, 0.22) * (0.55 + 0.55 * hash(q + 3.0)), ash), 0.0);
    }
    // Each scale is a little pillow: light along two of its sides.
    let edge = i.x < 2.0 || (i.y >= 1.0 && i.y < 2.0);
    return vec4f(vec3f(0.021, 0.02, 0.025) * (0.6 + 0.8 * hash(scale)) * select(0.7, 1.9, edge), 0.2);
}
const RIME: vec3f = vec3f(0.2, 0.28, 0.34);
/// In four steps, like everything that lies on stone here.
fn steps(k: f32, dots: f32) -> f32 { return clamp(floor(clamp(k * 1.6, 0.0, 1.0) * 4.0 + dots) / 4.0, 0.0, 1.0); }
/// What has been left on the floor in a cell: char, frost, damp. `left_here` in pools.rs puts it together.
fn left(a: f32) -> vec3f { let k = u32(a * 255.0 + 0.5); return vec3f(f32(k & 7u) / 7.0, f32((k >> 3u) & 3u) / 3.0, f32((k >> 5u) & 3u) / 3.0); }
fn left_at(at: vec2f) -> vec3f {
    let c = at * CELLS - 0.5; let i = vec2i(floor(c)); let f = c - floor(c);
    return mix(mix(left(pool(i).b), left(pool(i + vec2i(1, 0)).b), f.x), mix(left(pool(i + vec2i(0, 1)).b), left(pool(i + vec2i(1, 1)).b), f.x), f.y);
}
/// What grows here, over whatever else there is. `at`: where its foot is; `up`: where on the surface; `lack`: how much
/// thinner it is than at its foot. Clumps two grains across, light over dark, so it never looks laid on.
fn grown(at: vec2f, up: vec2f, lack: f32, under: vec3f, ao: f32) -> Lying {
    var o: Lying;
    o.is = false; o.over = 0.0; o.marked = false; o.glow = 0.0; o.gloss = 0.0; o.n = vec3f(0.0, 0.0, 1.0); o.color = under;
    let c = (floor(at * GRAINS) + 0.5) / GRAINS * CELLS - 0.5;
    let i = vec2i(floor(c)); let f = c - floor(c);
    let code = round(vec4f(pool(i).a, pool(i + vec2i(1, 0)).a, pool(i + vec2i(0, 1)).a, pool(i + vec2i(1, 1)).a) * 255.0);
    if (all(code < vec4f(3.5))) { return o; }
    let what = floor(code / 4.0);
    let near = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y) * step(vec4f(0.5), what);
    let have = near * (code - what * 4.0 + 1.0) / 4.0;
    let most = max(max(near.x, near.y), max(near.z, near.w));
    let kind = select(select(select(what.w, what.z, near.z >= most), what.y, near.y >= most), what.x, near.x >= most);
    let look = name_of(kind, 0); let seen = name_of(kind, 2);
    let q = floor(up * GRAINS);
    let clump = hash(floor((q + vec2f(floor(q.y / 2.0) % 2.0, 0.0)) / 2.0));
    let inside = dot(have, vec4f(1.0)) - lack - 0.16 - 0.5 * noise(q * 0.19) - 0.3 * clump;
    if (inside <= 0.0) { return o; }
    o.is = true;
    if (g.wet.x > 0.5 && seen.a > 0.5) { o.color = to_linear(seen.rgb); o.marked = true; return o; }
    let ink = to_linear(look.rgb);
    let tone = floor((0.55 * clump + 0.45 * noise(q * 0.31 + 11.0)) * 5.0) / 5.0;
    o.n = vec3f(clump - 0.5, hash(floor(q / 2.0) + 40.0) - 0.5, 1.0);
    if (look.a > 0.0) {
        // Threads over the stone, and buttons on them that shine.
        let thread = abs(noise(q * 0.23 + 5.0) - 0.5) < 0.09;
        // Every other row half a step along, and many a place empty, so nobody sees the rows.
        let row = floor(q.y / 4.0); let shift = q + vec2f(3.0 * (row % 2.0) + 3.0 * hash(vec2f(row, 7.0)), 0.0);
        let cell = vec2f(floor(shift.x / 6.0), row); let much = hash(cell + 3.0);
        let mid = (cell + 0.25 + 0.5 * vec2f(hash(cell), hash(cell + 9.0))) * vec2f(6.0, 4.0);
        let far = length(shift + 0.5 - mid) / max(3.2 * much - 0.9, 0.01);
        if (far < 1.0 && inside > 0.06) { o.color = ink * (1.1 - 0.5 * far); o.glow = look.a * (1.0 - 0.6 * far) * clamp(inside * 3.0, 0.3, 1.0); }
        else if (thread) { o.color = mix(ink, vec3f(0.42, 0.4, 0.34), 0.7) * ao * (0.4 + 0.5 * tone); }
        else { o.color = under * 0.5 + ink * 0.05 * ao; }
        return o;
    }
    // Leaves: the lowest are nearly black, the topmost catch the light.
    o.color = ink * ao * (0.3 + 1.15 * tone) * select(1.0, 0.5, inside < 0.05);
    if (clump > 0.93) { o.color = o.color * 1.5 + vec3f(0.01, 0.012, 0.0); }
    return o;
}

/// What a wall is of behind its face, fresh, by what the place is built of (the layers are the biomes in order), and how it
/// shines. `q`: which grain of the wall. Each has a pattern of its own, for eyes that cannot go by the colour.
fn inner(built: i32, q: vec2f) -> vec4f {
    let any_ = hash(q + 5.0);
    switch built {
        case 0: { // wood, split along the grain
            let long_ = hash(vec2f(q.x, floor((q.y + 9.0 * hash(vec2f(q.x, 3.0))) / 9.0)));
            return vec4f(vec3f(0.62, 0.37, 0.15) * (0.45 + 0.7 * long_), 0.0);
        }
        case 2, 4: { // courses of brick in mortar; burnt nearly black where it is hot
            let row = floor(q.y / 4.0); let x = q.x + 4.0 * (row - 2.0 * floor(row / 2.0)) + 960.0;
            let joint = q.y - row * 4.0 < 1.0 || x - floor(x / 8.0) * 8.0 < 1.0;
            let brick = (0.7 + 0.5 * hash(vec2f(floor(x / 8.0), row))) * (0.85 + 0.3 * any_);
            if (built == 2) { return vec4f(select(vec3f(0.36, 0.14, 0.08) * brick, vec3f(0.4, 0.38, 0.31), joint), 0.0); }
            return vec4f(select(vec3f(0.3, 0.09, 0.05) * brick, vec3f(0.07, 0.06, 0.065), joint), 0.0);
        }
        case 3: { // wet clay in smears, with pebbles in it
            let smear = floor(noise(vec2f(q.x * 0.13, q.y * 0.42)) * 4.0) / 4.0;
            let pebble = hash(floor(q / 2.0) + 60.0) > 0.9;
            return vec4f(select(vec3f(0.2, 0.15, 0.115) * (0.6 + 0.8 * smear), vec3f(0.42, 0.42, 0.4), pebble), 0.55);
        }
        case 5: { // bones, stacked with their ends out: rings with marrow in the middle
            let row = floor(q.y / 5.0); let x = q.x + 2.0 * (row - 2.0 * floor(row / 2.0)) + 960.0;
            let far = length(vec2f(x - floor(x / 5.0) * 5.0, q.y - row * 5.0) - 2.0);
            return vec4f(select(select(vec3f(0.62, 0.55, 0.4), vec3f(0.26, 0.11, 0.07), far < 1.1), vec3f(0.12, 0.1, 0.08), far > 2.3) * (0.85 + 0.3 * any_), 0.07);
        }
        default: { // stone, pale where it has just broken, in facets
            let facet = floor(noise(q * vec2f(0.31, 0.37) + 21.0) * 4.0) / 4.0;
            return vec4f(vec3f(0.5, 0.48, 0.44) * (0.6 + 0.6 * facet + 0.2 * any_), 0.07);
        }
    }
}
/// Where the stones are that a cracked wall loses, one with each good blow: along, up, and half their size.
fn stone(i: i32) -> vec4f {
    switch i {
        case 0: { return vec4f(0.3, 1.3, 0.15, 0.13); } case 1: { return vec4f(0.72, 0.85, 0.16, 0.13); }
        case 2: { return vec4f(0.68, 1.78, 0.17, 0.12); } case 3: { return vec4f(0.27, 0.45, 0.17, 0.13); }
        default: { return vec4f(0.28, 2.12, 0.15, 0.13); }
    }
}

/// What has been done to the wall here. `marks.rs` writes it: a solid tile's red says how cracked it is, its blue which of
/// the rows of holes beside the tile map is its own. Its alpha is the light behind it, as `packed` in `behind.rs` has it; under a sky it is how high the roof is.
struct Broken { color: vec3f, n: vec3f, whole: f32, glow: f32, gloss: f32 }
fn broken(at: vec3f, out_: vec3f, base: f32, built: i32, color: vec3f, n: vec3f) -> Broken {
    var o: Broken;
    o.color = color; o.n = n; o.whole = 1.0; o.glow = 0.0; o.gloss = 0.0;
    let t = vec2i(floor(at.xy - out_.xy * 0.5));
    let tile = tile_at(t);
    if (tile.r < 0.5) { return o; }
    let row = i32(round(tile.b * 255.0)) - 1; let cracked = tile.r < 0.95; let behind = select(u32(tile.a * 255.0 + 0.5), 0u, g.sun.w > 0.5);
    if (row < 0 && !cracked && behind == 0u) { return o; }
    let across = vec3f(abs(out_.y), abs(out_.x), 0.0);
    let q = floor(vec2f(dot(at, across), at.z) * GRAINS);
    let p = (q + 0.5) / GRAINS;
    let along = p.x - select(f32(t.x), f32(t.y), abs(out_.x) > 0.5);
    let rough = (noise(q * 0.45) - 0.5) * 0.7 + (hash(q) - 0.5) * 0.2;
    let fresh = inner(built, q);
    let much = f32(behind >> 6u); let root = vec3f(f32((behind >> 4u) & 3u), f32((behind >> 2u) & 3u), f32(behind & 3u)) / 3.0;
    let beyond = root * root * (0.4 + 0.2 * much); let shine = 0.12 + 0.17 * much;
    // The deepest of the holes it is in.
    var deep = -1.0; var off = vec2f(0.0);
    if (cracked || behind > 0u) {
        // Cracked through: a web of dark lines that widens with every blow. One that hides a room has only the light in it.
        let worn = select(0.0, clamp((tile.r * 255.0 - 140.0) / 90.0, 0.0, 1.0), cracked);
        let bend = vec2f(noise(p * 3.1), noise(p.yx * 3.7 + 9.0)) * 0.5;
        let line = min(abs(noise(p * vec2f(2.3, 1.7) + bend + 3.0) - 0.5), abs(noise(p * vec2f(1.5, 2.6) - bend + 17.0) - 0.5) + 0.012);
        let wide = select(0.0, 0.028 + 0.03 * worn, cracked);
        if (line < wide) { o.color = fresh.rgb * 0.09; o.whole = 0.0; }
        else if (cracked && line < wide + 0.012) { o.color = mix(color * 1.2, fresh.rgb, 0.4); o.whole = 0.5; }
        if (much > 0.0 && line < 0.007 + 0.006 * worn + 0.002 * much) { o.color = beyond; o.glow = shine; o.whole = 0.0; }
        // And stones gone from it, to be counted.
        let lost = i32(floor(worn * 5.0 + 0.95));
        for (var i = 0; i < lost; i++) {
            let s = stone(i);
            let d = (vec2f(along, p.y - base) - s.xy - 0.08 * (vec2f(hash(vec2f(t) + f32(i)), hash(vec2f(t) + f32(i) + 40.0)) - 0.5)) / s.zw;
            let e = 1.0 - max(abs(d.x), abs(d.y)) + rough * 0.45;
            if (e > deep) { deep = e; off = d; }
        }
    }
    if (row >= 0) {
        let own = vec2i(MAP + (row % 24) * 16, i32(CELLS) * MAP + 1 + row / 24);
        let side = select(select(1, 3, out_.y < 0.0), select(0, 2, out_.x < 0.0), abs(out_.x) > 0.5);
        for (var i = 0; i < 16; i++) {
            let c = textureLoad(ground, own + vec2i(i, 0), 0);
            if (c.b == 0.0) { break; }
            if (i32(c.a * 255.0 + 0.5) / 64 != side) { continue; }
            let d = (vec2f(along, p.y) - vec2f(c.r, c.g * 8.0 - 1.0)) / (c.b * 0.5);
            let e = 1.0 - length(d) + rough * 0.6;
            if (e > deep) { deep = e; off = d; }
        }
    }
    if (deep > 0.0) {
        // Hollow: it leans to its middle on every side. Fresh at the lip, darker the further in and the nearer under its upper one.
        let dark = clamp(deep * 2.1 + max(off.y, 0.0) * 0.6 - 0.12, 0.0, 1.0);
        o.color = fresh.rgb * mix(1.0, 0.07, floor(dark * 4.0 + 0.5) / 4.0);
        o.n = normalize(out_ - (across * off.x + vec3f(0.0, 0.0, off.y)) * 0.9);
        o.whole = 0.0; o.gloss = fresh.a; o.glow = 0.0;
        // What came loose lies on the lower lip.
        if (off.y < -0.3 && hash(floor(q / vec2f(2.0, 1.0)) + 71.0) > 0.45 + 0.5 * (off.y + 1.0)) { o.color = fresh.rgb * (0.55 + 0.5 * hash(q + 13.0)); o.n = normalize(out_ + vec3f(0.0, 0.0, 1.2)); }
        else if (much > 0.0 && deep > 0.5 && noise(q * 0.33 + 50.0) > 0.68 - 0.09 * much) { o.color = beyond; o.glow = shine; }
    } else if (deep > -0.12 && o.glow == 0.0) { o.color = mix(color * 1.2, fresh.rgb, 0.3); o.whole = 0.4; }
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
const GRAINS: f32 = 24.0; // to a tile
fn pool(c: vec2i) -> vec4f { return textureLoad(ground, clamp(c, vec2i(0), vec2i(i32(CELLS) * MAP - 1)), 0) * vec4f(255.0, 1.0, 1.0, 1.0); }
fn name_of(stuff: f32, k: i32) -> vec4f { return textureLoad(ground, vec2i(i32(stuff - 0.5) * 3 + k, i32(CELLS) * MAP), 0); }

/// Stripes for what is slick, dots for what carries a charge, a mesh for what sets fire, squares for what eats and bars for what bears a foot.
fn weave(q: vec2f, how: f32) -> bool {
    let k = i32(how * 5.0 + 0.5); let p = vec2i(q);
    if (k == 1) { return (p.x + p.y) % 6 < 2; }
    if (k == 2) { return p.x % 6 < 2 && (p.y + (p.x / 6 % 2) * 3) % 6 < 2; }
    if (k == 3) { return p.x % 7 < 2 || p.y % 7 < 2; }
    if (k == 5) { return p.y % 6 < 2; }
    return k == 4 && (p.x / 4 + p.y / 4) % 2 == 0;
}

fn frozen(stuff: f32) -> f32 { if (stuff < 0.5) { return 0.0; } return step(0.5, name_of(stuff, 1).b); }

fn lying(at: vec2f, water: bool, floor_: vec3f, ao: f32) -> Lying {
    var o: Lying;
    o.is = false; o.over = 0.0; o.marked = false; o.glow = 0.0; o.gloss = 0.0; o.n = vec3f(0.0, 0.0, 1.0); o.color = floor_;
    let q = floor(at * GRAINS);
    let c = (q + 0.5) / GRAINS * CELLS - 0.5;
    let i = vec2i(floor(c)); let f = c - floor(c);
    let a = pool(i); let b = pool(i + vec2i(1, 0)); let d = pool(i + vec2i(0, 1)); let e = pool(i + vec2i(1, 1));
    var what = round(vec4f(a.r, b.r, d.r, e.r));
    o.left = mix(mix(left(a.b), left(b.b), f.x), mix(left(d.b), left(e.b), f.x), f.y);
    // On standing water nothing lies but what is frozen.
    if (water) { what *= vec4f(frozen(what.x), frozen(what.y), frozen(what.z), frozen(what.w)); }
    let deep = vec4f(a.g, b.g, d.g, e.g);
    let struck = step(vec4f(0.5), vec4f(a.b, b.b, d.b, e.b));
    let near = vec4f((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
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
        let inside = all - 0.4 - rough;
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
            let thin = more.r > 0.5;
            let wave = q / GRAINS * vec2f(3.1, 4.3);
            let drift = select(0.0, time * 0.5, thin);
            let h = ripple(wave, drift);
            o.n = normalize(vec3f(h - ripple(wave + vec2f(0.13, 0.0), drift), h - ripple(wave + vec2f(0.0, 0.13), drift), select(1.6, 5.0, thin)));
            o.color = mix(floor_ * 0.4, ink * ao * select(0.8, 0.62, thin) * (0.8 + 0.4 * noise(q * 0.17 + 3.0)), o.over);
            // Where it heaves it catches what light there is, in short broken lines.
            let line = abs(fract(h * 2.6) - 0.5);
            if (thin && line < 0.07 && noise(q * 0.3 - drift) > 0.56) { o.color = o.color * 1.6 + vec3f(0.03) * o.gloss; }
            if (more.b > 0.5) {
                // Ice: level, still, clouded in patches, and cracked in long lines.
                o.n = normalize(vec3f(noise(q * 0.09) - 0.5, noise(q * 0.09 + 31.0) - 0.5, 9.0));
                let cloud = floor((0.35 + 0.5 * noise(q * 0.12 + 5.0) + 0.1 * dots) * 5.0) / 5.0;
                o.color = mix(floor_ * vec3f(0.5, 0.62, 0.7), ink * ao * 0.6, cloud * o.over);
                let bent = q + 9.0 * vec2f(noise(q * 0.07), noise(q * 0.07 + 17.0));
                if (abs(noise(bent * 0.11 + 3.0) - 0.5) < 0.02) { o.color = mix(o.color, ink * 1.1 * ao, 0.7); }
            }
            // It stands a little proud of the stone: a lip that catches the light, and a dark line under it.
            if (inside < 0.05) { o.color *= 0.62; } else if (inside < 0.11) { o.color = o.color * 1.5 + vec3f(0.012); }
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
    switch kind {
        case 1u: { // Meadow: green in the hollows, gold where it is dry.
            let gold = floor(clamp((broad - 0.42) * 3.0 + (fine - 0.5) * 0.5, 0.0, 1.0) * 4.0) / 4.0;
            return mix(mix(vec3f(0.035, 0.07, 0.022), vec3f(0.115, 0.165, 0.05), k), mix(vec3f(0.1, 0.092, 0.032), vec3f(0.27, 0.225, 0.09), k), gold);
        }
        case 2u: { return mix(mix(vec3f(0.02, 0.04, 0.014), vec3f(0.07, 0.115, 0.03), k), mix(vec3f(0.05, 0.03, 0.014), vec3f(0.15, 0.085, 0.032), k), floor(clamp((broad - 0.35) * 2.6, 0.0, 1.0) * 3.0 + fine * 0.8) / 3.8); }
        case 3u: { return mix(vec3f(0.23, 0.17, 0.09), vec3f(0.5, 0.41, 0.25), 0.35 + 0.65 * k * (0.7 + 0.3 * broad)); }
        case 4u: {
            // Rock lies in beds, a little out of level, with cracks across them.
            let bed = select(blot, fract(at.y * 1.7 + 0.35 * noise(at * 0.9)), wall);
            let crack = step(abs(noise(p * vec2f(0.17, 0.09) + 21.0) - 0.5), 0.035 * sharp);
            let c = mix(vec3f(0.085, 0.09, 0.105), vec3f(0.27, 0.265, 0.27), floor((bed * 0.55 + tone * 0.5) * 5.0) / 5.0) * mix(1.0, 0.45, crack);
            return select(mix(c, vec3f(0.07, 0.12, 0.03), step(0.62, broad * 0.75 + fine * 0.3)), c, wall);
        }
        case 5u: { return mix(vec3f(0.025, 0.045, 0.025), vec3f(0.11, 0.13, 0.05), k) * (0.75 + 0.5 * broad); }
        default: { return mix(vec3f(0.12, 0.085, 0.05), vec3f(0.31, 0.235, 0.145), k); }
    }
}
