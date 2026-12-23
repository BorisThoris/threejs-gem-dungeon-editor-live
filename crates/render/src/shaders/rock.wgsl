// Rock nobody squared: the walls, roof and ground of caves. Worked out from where a grain is and from nothing else, so that beds and
// veins run round corners, from wall to floor, and on into whatever is dug out of it. It is one mass, broken in beds and faces: what
// tells one from the next is how it takes the light. No line goes round a block; that is masonry.

struct Rock { color: vec3f, n: vec3f, gloss: f32, glow: f32 }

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
fn rock(biome: i32, at: vec3f, out_: vec3f) -> Rock {
    var dark = vec3f(0.05, 0.05, 0.06); var pale = vec3f(0.25, 0.24, 0.25); var on = vec3f(0.33, 0.32, 0.3); var wet = 0.0;
    switch biome {
        case 0: { dark = vec3f(0.04, 0.027, 0.018); pale = vec3f(0.2, 0.14, 0.09); on = vec3f(0.22, 0.12, 0.055); }
        case 2: { dark = vec3f(0.036, 0.042, 0.034); pale = vec3f(0.2, 0.2, 0.165); on = vec3f(0.085, 0.16, 0.03); }
        case 3: { dark = vec3f(0.022, 0.036, 0.046); pale = vec3f(0.13, 0.19, 0.21); on = vec3f(0.05, 0.13, 0.12); wet = 0.45; }
        case 4: { dark = vec3f(0.019, 0.015, 0.018); pale = vec3f(0.13, 0.1, 0.1); on = vec3f(0.95, 0.24, 0.035); }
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
    let big = block(q);
    let small = block(q * 2.3 + big.id * 5.3);
    let long_ = block(vec3f(p.xy * 0.2, p.z * 0.3 + dot(p.xy, vec2f(0.05, -0.04))) + bend * 0.12 + 19.0);
    let fine = mix(0.5, hash3(cell), sharp);
    let blot = lumps(p * 1.9 + 11.0);
    let own = hash3(big.id + 3.0); let bit = hash3(small.id + 9.0);
    // Every block has its own face, and every flake of it a little of its own. What is walked on is worn, and shows less of it.
    let much = 1.0 - 0.6 * up - 0.4 * roof;
    var o: Rock;
    o.n = normalize(out_ + (thrown(big.id) * 1.1 + thrown(small.id) * 0.55 * sharp) * much);
    let tone = clamp(0.1 + 0.26 * own + 0.16 * bit + 0.42 * blot + 0.2 * (fine - 0.5), 0.0, 1.0);
    o.color = mix(dark, pale, floor(tone * 6.0 + 0.5) / 6.0);
    // A bed stands out over the one below it: under its lower edge is its shadow, along its upper one light. Cracks are few and
    // long, and lost again after a tile or two.
    let gap = long_.crack < 0.003 + 0.011 * blot && lumps(p * 0.3 + 40.0) > 0.54;
    // Not every bed has slid: courses all of a height would be masonry.
    let under = own > 0.5 && big.crack < (0.05 + 0.09 * blot) * wall && big.next.z < -0.5;
    if (gap) { o.color = dark * 0.45; }
    else if (under) { o.color = mix(o.color, dark * 0.6, 0.75); }
    else if (own > 0.5 && big.crack < 0.12 * wall && big.next.z > 0.45) { o.color *= 1.25; }
    else if (small.crack < 0.08 * wall && small.next.z < -0.55 && bit > 0.45 && sharp > 0.3) { o.color *= 0.72; }
    o.gloss = 0.05 + wet * step(0.5, blot + 0.2 * own); o.glow = 0.0;
    switch biome {
        case 0: { // Roots, thick as an arm, running down out of the roof.
            let run = dot(p.xy, vec2f(0.62, 0.55)) + 0.45 * bend.x + 0.1 * p.z;
            let cord = abs(fract(run) - 0.5);
            if (cord < 0.05 * (0.5 + own) && noise(p.xy * 0.45 + 50.0) > 0.42 + 0.2 * up) { o.color = on * (1.15 - cord * 9.0) * (0.75 + 0.5 * fine); }
        }
        case 2: { // Moss lies on what faces up, and hangs a little way down from there.
            let lies = 0.36 * up + 0.56 * roof + (0.6 + 0.09 * p.z) * wall;
            let k = lumps(p * 0.8 + 21.0) * 0.6 + lumps(p * 3.1) * 0.25 + 0.15 * fine;
            if (k > lies) { o.color = on * (0.45 + 0.9 * floor((k - lies) * 14.0 + fine) / 5.0); o.n = normalize(mix(o.n, out_, 0.5)); }
        }
        case 3: { // Lime come out of the water, in streaks.
            if (wall > 0.5 && noise(vec2f(dot(p.xy, vec2f(3.0, 2.6)), p.z * 0.35) + 8.0) > 0.66) { o.color = mix(o.color, on * 1.5, 0.6); o.gloss = 0.6; }
        }
        case 4: { // Slag: not all of it has gone cold. It wells up in a few places, wide and bright, and runs out along the cracks.
            let heat = clamp((lumps(p * 0.2 + 60.0) - 0.56) * 4.5, 0.0, 1.0);
            let wide = 0.055 * heat * heat * (0.6 + 0.8 * blot);
            if (heat > 0.0 && long_.crack < wide) {
                let core = 1.0 - long_.crack / wide;
                o.color = mix(vec3f(0.3, 0.03, 0.01), on, clamp(core * 0.7 + heat * 0.5, 0.0, 1.0)) * (0.7 + 0.3 * fine);
                o.glow = clamp(0.08 + 0.6 * heat * core, 0.0, 0.6);
            }
        }
        case 5: { // Dripstone in curtains.
            if (wall > 0.5) { let fold = sin(dot(p.xy, vec2f(8.5, 7.0)) + 5.0 * noise(vec2f(p.x + p.y, p.z * 0.3))); o.color *= 0.84 + 0.24 * fold; }
        }
        default: { // Veins of something paler.
            if (abs(lumps(p * vec3f(0.16, 0.16, 0.5) + 0.25 * bend + 90.0) - 0.5) < 0.006 && blot > 0.45) { o.color = mix(o.color, on, 0.7); }
        }
    }
    return o;
}
