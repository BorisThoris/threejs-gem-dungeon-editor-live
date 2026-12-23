// Rock nobody squared: the walls, roof and ground of caves. Worked out here and not painted, so that it runs round corners and up
// slopes without a seam and never repeats. It lies in blocks with cracks between, as big in the pixel as everything else.

struct Rock { color: vec3f, n: vec3f, gloss: f32, glow: f32 }

/// Which block a place is in, and how far it is from the crack to the next: its number twice over, the way to its middle, the crack.
struct Block { id: vec2f, off: vec2f, crack: f32 }
fn block(p: vec2f) -> Block {
    let c = floor(p); let f = p - c;
    var o: Block;
    var first = 9.0; var second = 9.0;
    for (var k = 0; k < 9; k++) {
        let d = vec2f(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let id = c + d;
        let to = d + 0.15 + 0.7 * vec2f(hash(id), hash(id + 37.0)) - f;
        let far = dot(to, to);
        if (far < first) { second = first; first = far; o.id = id; o.off = to; } else if (far < second) { second = far; }
    }
    o.crack = sqrt(second) - sqrt(first);
    return o;
}

/// `at`: the point; `up`: the same on its surface, along and up; `how`: 0 ground, 1 roof, 2 wall; `biome` in the order of `Biome`.
fn rock(biome: i32, how: i32, at: vec3f, up: vec2f, side: vec3f, top: vec3f, out_: vec3f) -> Rock {
    var dark = vec3f(0.05, 0.05, 0.06); var pale = vec3f(0.25, 0.24, 0.25); var on = vec3f(0.33, 0.32, 0.3); var wet = 0.0;
    switch biome {
        case 0: { dark = vec3f(0.04, 0.027, 0.018); pale = vec3f(0.2, 0.14, 0.09); on = vec3f(0.22, 0.12, 0.055); }
        case 2: { dark = vec3f(0.036, 0.042, 0.034); pale = vec3f(0.2, 0.2, 0.165); on = vec3f(0.085, 0.16, 0.03); }
        case 3: { dark = vec3f(0.022, 0.036, 0.046); pale = vec3f(0.13, 0.19, 0.21); on = vec3f(0.05, 0.13, 0.12); wet = 0.45; }
        case 4: { dark = vec3f(0.019, 0.015, 0.018); pale = vec3f(0.13, 0.1, 0.1); on = vec3f(0.95, 0.24, 0.035); }
        case 5: { dark = vec3f(0.08, 0.068, 0.05); pale = vec3f(0.38, 0.34, 0.26); on = vec3f(0.46, 0.43, 0.36); }
        default: {}
    }
    // Too far off to tell one pixel from the next it goes even, or it would crawl.
    let sharp = 1.0 - smoothstep(8.0, 22.0, distance(at, g.eye.xyz));
    let p = (floor(up * PPU) + 0.5) / PPU;
    let bend = vec2f(noise(p * 1.3 + 3.0), noise(p * 1.3 + 71.0)) - 0.5;
    // On a wall the beds lie, wider than they are high and a little out of level; underfoot and overhead there are only lumps.
    var q = p * vec2f(1.15, 1.15) + bend * 0.9;
    if (how == 2) { q = vec2f(p.x * 0.75 + bend.x * 0.7, p.y * 1.7 + p.x * 0.11 + bend.y * 1.1); }
    if (how == 0) { q = p * 0.9 + bend; }
    let big = block(q);
    let small = block(q * 2.6 + big.id * 5.3);
    let fine = mix(0.5, hash(floor(up * PPU)), sharp);
    let blot = noise(p * 1.9 + 11.0);
    let own = hash(big.id + 3.0); let bit = hash(small.id + 9.0);
    // Every block has its own tilt, and every flake of it a little of its own.
    let much = select(0.62, 0.3, how == 0);
    let tilt = (vec2f(hash(big.id + 13.0), hash(big.id + 29.0)) - 0.5) * 1.3 * much + (vec2f(hash(small.id + 5.0), hash(small.id + 19.0)) - 0.5) * much * sharp - big.off * 0.35 * much;
    var o: Rock;
    o.n = normalize(out_ + side * tilt.x + top * tilt.y);
    let tone = clamp(0.12 + 0.34 * own + 0.2 * bit + 0.3 * blot + 0.16 * (fine - 0.5), 0.0, 1.0);
    o.color = mix(dark, pale, floor(tone * 6.0 + 0.5) / 6.0);
    // Cracks: wide between blocks, hairs within one. The upper lip of a block catches the light.
    let wide = select(0.075, 0.05, how == 0);
    let gap = big.crack < wide * (0.6 + 0.8 * blot);
    let hair = small.crack < 0.055 && bit > 0.45 && sharp > 0.3;
    if (gap) { o.color = mix(o.color, dark * 0.45, 0.9); }
    else if (hair) { o.color *= 0.62; }
    else if (big.crack < wide * 2.4 && ((big.off.y < 0.0) == (how == 2))) { o.color *= 1.28; }
    o.gloss = 0.05 + wet * step(0.5, blot + 0.2 * own); o.glow = 0.0;
    switch biome {
        case 0: { // Roots, thick as an arm, running down out of the roof.
            let run = select(p.x + 0.5 * bend.y, noise(p * 0.55) * 6.0, how != 2);
            let cord = abs(fract(run * 0.62 + 0.35 * noise(p * vec2f(0.8, 0.5))) - 0.5);
            if (cord < 0.055 * (0.5 + own) && noise(p * 0.45 + 50.0) > 0.42) { o.color = on * (1.15 - cord * 9.0) * (0.75 + 0.5 * fine); o.n = normalize(out_ + side * (fract(run * 0.62) - 0.5) * 6.0); }
        }
        case 2: { // Moss lies on what faces up, and hangs a little way down from there.
            let lies = select(select(0.36, 0.56, how == 1), 0.6 + 0.09 * at.z, how == 2);
            let k = noise(p * 0.8 + 21.0) * 0.6 + noise(p * 3.1) * 0.25 + 0.15 * fine;
            if (k > lies && !gap) { o.color = on * (0.45 + 0.9 * floor((k - lies) * 14.0 + fine) / 5.0); o.n = normalize(mix(o.n, out_, 0.5)); }
        }
        case 3: { // Lime come out of the water, in streaks.
            if (how == 2 && noise(vec2f(p.x * 3.4, p.y * 0.35) + 8.0) > 0.66) { o.color = mix(o.color, on * 1.5, 0.6); o.gloss = 0.6; }
        }
        case 4: { // Slag: not all of it has gone cold.
            let hot = noise(p * 0.5 + 60.0) - 0.56 - 0.08 * f32(how);
            if (gap && hot > 0.0) { o.color = on * (0.45 + 0.55 * fine); o.glow = clamp(hot * 3.5, 0.12, 0.6); }
        }
        case 5: { // Dripstone in curtains, and in the ground a rib or two of something big.
            if (how == 2) { let fold = sin(p.x * 11.0 + 5.0 * noise(vec2f(p.x * 1.1, p.y * 0.3))); o.n = normalize(o.n + side * fold * 0.55); o.color *= 0.86 + 0.2 * fold; }
        }
        default: { // Veins of something paler.
            if (abs(noise(p * 0.7 + bend + 90.0) - 0.5) < 0.012) { o.color = mix(o.color, on, 0.7); }
        }
    }
    return o;
}
