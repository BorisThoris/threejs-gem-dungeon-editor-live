// Rock nobody squared: the walls, roof and ground of caves. Worked out from where a grain is and from nothing else, so that beds and
// veins run round corners, from wall to floor, and on into whatever is dug out of it. It is one mass, broken in beds and faces: what
// tells one from the next is how it takes the light. No line goes round a block; that is masonry.

fn hash3(p: vec3f) -> f32 { return hash(p.xy + p.z * vec2f(31.7, 17.3)); }
/// Lumps in the rock: a slice of the flat noise, slanted so that it changes whichever way one goes.
fn lumps(p: vec3f) -> f32 { return noise(p.xy + p.z * vec2f(0.83, -0.61)); }

/// Which block a place is in, how far it is from its edge, and which way the next one lies over that.
struct Block { id: vec3f, crack: f32, next: vec3f }
fn block(p: vec3f) -> Block {
    // The eight middles round it are near enough, as none is far from the middle of its own.
    let c = floor(p - 0.5); let f = p - c;
    var o: Block;
    var first = 9.0; var second = 9.0; var to = vec3f(0.0); var beyond = vec3f(0.0);
    for (var k = 0; k < 8; k++) {
        let d = vec3f(f32(k & 1), f32((k >> 1u) & 1), f32(k >> 2u));
        let id = c + d;
        let r = hash3(id);
        let way = d + 0.24 + 0.52 * vec3f(r, fract(r * 57.31), fract(r * 131.7)) - f;
        let far = dot(way, way);
        if (far < first) { second = first; beyond = to; first = far; to = way; o.id = id; } else if (far < second) { second = far; beyond = way; }
    }
    o.crack = sqrt(second) - sqrt(first);
    o.next = normalize(beyond - to + vec3f(0.0001, 0.0, 0.0));
    return o;
}
fn thrown(id: vec3f) -> vec3f { let r = hash3(id + 13.0); return vec3f(r, fract(r * 71.9), fract(r * 153.3)) - 0.5; }

/// `at`: the point; `out_`: which way it faces; `biome` in the order of `Biome`.
fn rock(biome: i32, at: vec3f, out_: vec3f) -> Seen {
    var dark = vec3f(0.05, 0.05, 0.06); var pale = vec3f(0.25, 0.24, 0.25); var on = vec3f(0.33, 0.32, 0.3); var wet = 0.0; var wide = vec4f(0.16, 0.16, 0.5, 90.0);
    switch biome {
        case 0: { dark = vec3f(0.04, 0.027, 0.018); pale = vec3f(0.2, 0.14, 0.09); on = vec3f(0.15, 0.095, 0.055); }
        case 2: { dark = vec3f(0.036, 0.042, 0.034); pale = vec3f(0.2, 0.2, 0.165); on = vec3f(0.085, 0.16, 0.03); wide = vec4f(0.8, 0.8, 0.8, 21.0); }
        case 3: { dark = vec3f(0.022, 0.036, 0.046); pale = vec3f(0.13, 0.19, 0.21); on = vec3f(0.05, 0.13, 0.12); wet = 0.45; }
        case 4: { dark = vec3f(0.019, 0.015, 0.018); pale = vec3f(0.13, 0.1, 0.1); on = vec3f(0.95, 0.24, 0.035); wide = vec4f(0.2, 0.2, 0.2, 60.0); }
        case 5: { dark = vec3f(0.08, 0.068, 0.05); pale = vec3f(0.38, 0.34, 0.26); on = vec3f(0.46, 0.43, 0.36); }
        default: {}
    }
    // Too far off to tell one grain from the next it goes even, or it would crawl.
    let sharp = 1.0 - smoothstep(8.0, 22.0, distance(at, g.eye.xyz));
    let cell = floor((at - out_ * 0.01) * GRAINS);
    let p = (cell + 0.5) / GRAINS;
    let up = smoothstep(0.35, 0.75, out_.z); let roof = smoothstep(0.35, 0.75, -out_.z); let wall = 1.0 - up - roof;
    // Beds: wider than they are high, out of level, and bent. Rock breaks straight: what bends is where it lies, not its edges.
    let bend = vec3f(noise(p.yz * 0.5 + 3.0), noise(p.xz * 0.5 + 31.0), lumps(p * 0.4 + 71.0)) - 0.5;
    let q = vec3f(p.xy * 0.55 + bend.xy, p.z * 1.2 + dot(p.xy, vec2f(0.31, -0.23)) + bend.z * 2.6);
    var all: array<Block, 3>;
    for (var k = 0; k < 3; k++) {
        var to = q;
        if (k == 1) { to = q * 2.3 + all[0].id * 5.3; }
        if (k == 2) { to = vec3f(p.xy * 0.2, p.z * 0.3 + dot(p.xy, vec2f(0.05, -0.04))) + bend * 0.12 + 19.0; }
        all[k] = block(to);
    }
    let big = all[0]; let small = all[1]; let long_ = all[2];
    let fine = mix(0.5, hash3(cell), sharp);
    let blot = lumps(p * 1.9 + 11.0); let flake = lumps(p * 3.6 + 7.0);
    let far = lumps(p * wide.xyz + 0.25 * bend + wide.w); // what it has of its own goes by this
    let own = hash3(big.id + 3.0); let bit = hash3(small.id + 9.0);
    // Every block has its own face, and every flake of it a little of its own. What is walked on is worn, and shows less of it.
    // Under a roof that hangs in steps lies no bed.
    let upright = smoothstep(0.6, 0.95, wall);
    let much = 1.0 - 0.6 * up - 0.4 * roof;
    var o: Seen; o.marked = false;
    o.n = normalize(out_ + (thrown(big.id) * 1.1 + thrown(small.id) * 0.55 * sharp) * much);
    let tone = clamp(0.1 + 0.26 * own + 0.16 * bit + 0.42 * blot + 0.2 * (fine - 0.5), 0.0, 1.0);
    o.color = mix(dark, pale, floor(tone * 6.0 + 0.5) / 6.0);
    // A bed stands out over the one below it: under its lower edge is its shadow, along its upper one light. Cracks are few and
    // long, and lost again after a tile or two.
    let gap = long_.crack < 0.003 + 0.011 * blot && lumps(p * 0.3 + 40.0) > 0.54;
    // Not every bed has slid: courses all of a height would be masonry.
    let under = own > 0.5 && big.crack < (0.05 + 0.09 * blot) * upright && big.next.z < -0.5;
    if (gap) { o.color = dark * 0.45; }
    else if (under) { o.color = mix(o.color, dark * 0.6, 0.75); }
    else if (own > 0.5 && big.crack < 0.12 * upright && big.next.z > 0.45) { o.color *= 1.25; }
    else if (small.crack < 0.08 * upright && small.next.z < -0.55 && bit > 0.45 && sharp > 0.3) { o.color *= 0.72; }
    o.gloss = 0.05 + wet * step(0.5, blot + 0.2 * own); o.glow = 0.0;
    switch biome {
        case 0: { // Roots, thick as an arm, running down out of the roof.
            let run = dot(p.xy, vec2f(0.62, 0.55)) + 0.6 * bend.x + 0.5 * noise(p.xy * 0.9 + p.z * 0.4) + 0.1 * p.z;
            let cord = abs(fract(run) - 0.5);
            let thick = 0.1 * (0.35 + blot);
            if (cord < thick && noise(p.xy * 0.45 + 50.0) > 0.46 + 0.14 * up) {
                // Round, so dark at both sides, with a grain along it.
                let k = cord / thick;
                o.color = on * (1.1 - 0.85 * k * k) * (0.7 + 0.6 * hash(vec2f(floor(run * 60.0), 3.0)));
            }
        }
        case 2: { // Moss lies on what faces up, and hangs a little way down from there.
            let lies = 0.36 * up + 0.56 * roof + (0.6 + 0.09 * p.z) * wall;
            let k = far * 0.6 + flake * 0.25 + 0.15 * fine;
            if (k > lies) { o.color = on * (0.45 + 0.9 * floor((k - lies) * 14.0 + fine) / 5.0); o.n = normalize(mix(o.n, out_, 0.5)); }
        }
        case 3: { // Lime come out of the water, in streaks.
            if (wall > 0.5 && noise(vec2f(dot(p.xy, vec2f(3.0, 2.6)), p.z * 0.35) + 8.0) > 0.66) { o.color = mix(o.color, on * 1.5, 0.6); o.gloss = 0.6; }
        }
        case 4: { // Slag: not all of it has gone cold. It wells up in a few places, wide and bright, and runs out along the cracks.
            let heat = clamp((far - 0.56) * 4.5, 0.0, 1.0);
            let across = 0.03 * heat * heat * (0.6 + 0.8 * blot);
            if (heat > 0.0 && long_.crack < across) {
                let core = 1.0 - long_.crack / across;
                o.color = mix(vec3f(0.3, 0.03, 0.01), on, clamp(core * 0.7 + heat * 0.5, 0.0, 1.0)) * (0.7 + 0.3 * fine);
                o.glow = clamp(0.08 + 0.6 * heat * core, 0.0, 0.6);
                // A crust swims on it.
                if (flake > 0.27 + 0.33 * core) { o.color *= 0.22; o.glow *= 0.15; }
            }
        }
        case 5: { // Dripstone in curtains.
            if (wall > 0.5) { let fold = sin(dot(p.xy, vec2f(8.5, 7.0)) + 5.0 * noise(vec2f(p.x + p.y, p.z * 0.3))); o.color *= 0.84 + 0.24 * fold; }
        }
        default: { // Veins of something paler.
            if (abs(far - 0.5) < 0.006 && blot > 0.45) { o.color = mix(o.color, on, 0.7); }
        }
    }
    return o;
}

/// How much is broken out of the edge at a corner of the grid, at a height: the same from both sides of it.
fn notch(corner: vec2f, z: f32) -> f32 {
    let h = floor(z * GRAINS) / GRAINS; let id = hash(corner + 5.0) * 90.0;
    return clamp(0.34 * (noise(vec2f(h * 1.7 + id, id)) - 0.42) + 0.12 * (noise(vec2f(h * 6.0 - id, id)) - 0.5), 0.0, 0.12); // deeper, and one looks into the shadow behind it
}

/// A cave has a program of its own, made when somebody first comes into one: it would not fit into that of what is built.
@fragment fn fs_cave(m: Mid) -> Surface {
    let kind = m.meta_.x; let by = m.meta_.z; let time = g.eye.w;
    let wall = kind >= 2u && kind <= 5u; let water = kind == 6u;
    // Outwards, and to the right as someone facing the surface sees it.
    var out_ = vec3f(0.0, 0.0, select(1.0, -1.0, kind == 1u)); var side = vec3f(1.0, 0.0, 0.0); var top = vec3f(0.0, -1.0, 0.0);
    if (wall) {
        let a = f32(kind - 2u);
        out_ = vec3f(select(0.0, 1.0 - a, a == 0.0 || a == 2.0), select(0.0, 2.0 - a, a == 1.0 || a == 3.0), 0.0);
        side = vec3f(out_.y, -out_.x, 0.0); top = vec3f(0.0, 0.0, 1.0);
    }
    let facet = faces(m.at);
    let l = m.uv.x * m.size.x; let r = (1.0 - m.uv.x) * m.size.x;
    let band = select(vec2f(0.0), m.lean * 4.0, wall);
    let u = m.uv.y * m.size.y + band.x; let d = (1.0 - m.uv.y) * m.size.y + band.y;
    let ao = dark(by, wall, l, r, u, d);
    var facing = select(facet, normalize(vec3f(m.lean, 1.0)), kind == 0u);
    var at = m.at; var dry = 0.0;
    if (wall) {
        // From behind it is seen through what broke out of an edge: then what lies beyond is, and not the dark inside of the rock.
        if (dot(facet, out_) < 0.0) { discard; }
        // `side` runs one way and the tiles the other on two of the four sides.
        let ahead = side * select(1.0, -1.0, side.x + side.y < 0.0);
        // Of its two ends, the nearer.
        let first = l < r; let near = min(l, r); let way = select(ahead, -ahead, first);
        if ((by & select(32u, 16u, first)) != 0u) {
            // Bits are out of the edge itself. Only where it stands against what lies beyond: whoever sees both faces would look into the rock.
            // On this side of it what broke lies wider, and takes the light between the two faces.
            let out = notch(round(m.at.xy + way.xy * near), m.at.z);
            if (near < out && dot(g.eye.xyz - m.at, way) < 0.0) { discard; }
            if (near < 0.07 + 1.6 * out) { facing = normalize(facing + way * 0.8); }
        }
    } else if (water) {
        facing = vec3f(0.0, 0.0, 1.0);
        // Rock runs out under it, further here than there, and is dark where it is wet.
        let p = floor(m.at.xy * 16.0);
        let next = min(min(select(9.0, l, (by & 1u) != 0u), select(9.0, r, (by & 2u) != 0u)), min(select(9.0, u, (by & 4u) != 0u), select(9.0, d, (by & 8u) != 0u)));
        let cut = vec4f(length(vec2f(l, u)), length(vec2f(r, u)), length(vec2f(l, d)), length(vec2f(r, d)));
        let near = min(next, min(min(select(9.0, cut.x, (by & 16u) != 0u), select(9.0, cut.y, (by & 32u) != 0u)), min(select(9.0, cut.z, (by & 64u) != 0u), select(9.0, cut.w, (by & 128u) != 0u))));
        dry = clamp((0.1 + 0.75 * noise(p * 0.09 + 3.0) + 0.05 * (hash(p) - 0.5) + 0.03 * sin(time * 0.8) - near) * 3.0, 0.0, 1.0);
        if (dry == 0.0) { at += vec3f(noise(at.xy * 2.0 + time * 0.4) - 0.5, noise(at.yx * 2.3 - time * 0.33) - 0.5, 0.0) * 0.2; }
    }
    var s = rock(i32(m.meta_.y) % 6, at, facing);
    if (wall) { let k = broken(m.at, out_, s.color, s.n); s.color = k.color; s.n = k.n; s.glow *= k.whole; s.gloss *= k.whole; }
    if (kind == 1u) { s.color *= 0.8; }
    if (wall || kind == 1u) { let k = sooted(m, wall, out_, side, d, ao, s.color); s.color = k.rgb; s.gloss *= k.a; s.glow *= k.a; }
    s.color *= ao;
    if (water && dry > 0.0) { s.color *= mix(0.4, 0.95, floor(dry * 4.0) / 4.0); s.gloss = 0.7 * (1.0 - dry); s.glow = 0.0; }
    else if (water) {
        let q = floor(m.at.xy * PPU) / PPU * vec2f(2.1, 2.9);
        let e = 0.15; let h0 = ripple(q, time);
        s.n = normalize(vec3f((h0 - ripple(q + vec2f(e, 0.0), time)) * 0.9, (h0 - ripple(q + vec2f(0.0, e), time)) * 0.9, 1.0));
        s.color = s.color * vec3f(0.16, 0.3, 0.36) + vec3f(0.001, 0.005, 0.007); s.gloss = 1.0; s.glow = 0.0;
    }
    return covered(m, wall, out_, side, top, ao, s);
}
