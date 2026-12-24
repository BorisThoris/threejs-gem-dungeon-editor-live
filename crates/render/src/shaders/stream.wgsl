// Running water. Three kinds of piece: 0 the top of it on one tile, 1 one tile's width of it falling, 2 rock it has wetted.
struct In {
    @location(0) at: vec4f,   // x, y, kind; of a fall: which layer; of a top: the colour of what is adrift, as one number
    @location(1) z: vec4f,    // 0: height at the corners, north-west first. 1: lip, foot, how far out it lands, half its width. 2: top, bottom, and the fall's
    @location(2) drop: vec4f, // 0: where water comes down in this pool, half as wide as that is (below 0: from north to south), from how high. 1, 2: which way it faces; seconds it falls, or how far to the side
    @location(3) flow_a: vec4f, @location(4) flow_b: vec4f, // which way it runs at the corners, in quarters of 16 tiles a second
    @location(5) foam: vec4f, // how white it is there
    @location(6) meta_: vec4u, // 0: which neighbours are dry; depth * 200; 1 in a pool; 1 if anything is adrift there. 1: bit 0 and 1, goes on to that side
    @location(7) slick: vec4f, // how thick what is adrift lies at the corners
    @location(8) lid: u32,    // which of its 16 cells have something on them that stands; its colour is then that of the tile
}
struct Mid {
    @builtin(position) clip: vec4f, @location(0) at: vec3f, @location(1) uv: vec2f,
    @location(2) @interpolate(flat, either) kind: vec4f, @location(3) @interpolate(flat, either) z: vec4f, @location(4) @interpolate(flat, either) drop: vec4f,
    @location(5) @interpolate(flat, either) flow_a: vec4f, @location(6) @interpolate(flat, either) flow_b: vec4f, @location(7) @interpolate(flat, either) foam: vec4f, @location(8) @interpolate(flat, either) meta_: vec4u, @location(9) @interpolate(flat, either) slick: vec4f,
    @location(10) @interpolate(flat, either) lid: u32,
}
struct Surface { @location(0) color: vec4f, @location(1) shape: vec4f }
const FAST: f32 = 4.0;
const BENDS: f32 = 10.0;
const FINE: f32 = 24.0; // grains to a tile, as on the floor

@vertex fn vs(@builtin(vertex_index) i: u32, v: In) -> Mid {
    var o: Mid;
    let c = corner(i % 6u);
    var at = vec3f(0.0); o.uv = c;
    if (v.at.z < 0.5) { at = vec3f(v.at.xy + c, v.z[u32(c.x) + 2u * u32(c.y)]); }
    else {
        let side = vec2f(v.drop.y, -v.drop.x);
        if (v.at.z < 1.5) {
            // It leaves at a walk and comes down like anything that falls: strips of equal time.
            let t = (f32(i / 6u) + c.y) / BENDS;
            let more = 1.0 + 0.16 * v.at.w;
            at = vec3f(v.at.xy + side * (c.x * 2.0 - 1.0) * v.z.w + v.drop.xy * v.z.z * t * more, mix(v.z.x, v.z.y - 0.02, t * t));
            o.uv = vec2f(c.x, t);
        } else { at = vec3f(v.at.xy + side * (c.x - 0.5), mix(v.z.x, v.z.y, c.y)); }
    }
    o.clip = place(at); o.at = at; o.kind = v.at; o.z = v.z; o.drop = v.drop; o.flow_a = v.flow_a; o.flow_b = v.flow_b; o.foam = v.foam; o.meta_ = v.meta_; o.slick = v.slick; o.lid = v.lid;
    return o;
}

/// Whether something stands on that cell of the tile.
fn lies(lid: u32, on: vec2i) -> bool { return all(on >= vec2i(0)) && all(on < vec2i(4)) && ((lid >> u32(on.x + on.y * 4)) & 1u) == 1u; }

@fragment fn fs(m: Mid) -> Surface {
    let time = g.eye.w;
    let q = (floor(m.at.xy * FINE) + 0.5) / FINE;
    let p = floor(m.at.xy * FINE);
    let u = clamp(q - m.kind.xy, vec2f(0.0), vec2f(1.0));
    let v = mix(mix(m.flow_a.xy, m.flow_a.zw, u.x), mix(m.flow_b.xy, m.flow_b.zw, u.x), u.y) * FAST;
    let rush = mix(mix(m.foam.x, m.foam.y, u.x), mix(m.foam.z, m.foam.w, u.x), u.y);
    // How far the bank is, and it wanders.
    let by = m.meta_.x;
    let r = 1.0 - u;
    var near = min(min(select(9.0, u.x, (by & 1u) != 0u), select(9.0, r.x, (by & 2u) != 0u)), min(select(9.0, u.y, (by & 4u) != 0u), select(9.0, r.y, (by & 8u) != 0u)));
    near = min(near, min(min(select(9.0, length(u), (by & 16u) != 0u), select(9.0, length(vec2f(r.x, u.y)), (by & 32u) != 0u)), min(select(9.0, length(vec2f(u.x, r.y)), (by & 64u) != 0u), select(9.0, length(r), (by & 128u) != 0u))));
    let reach = 0.05 + 0.3 * noise(q * 1.9 + 3.0) + 0.09 * (hash(p) - 0.5) + 0.015 * sin(time * 1.3 + q.x * 3.0);
    let off = near - reach;
    if (off < 0.0) { discard; }
    let dots = bayer(vec2i(p));
    let deep = f32(m.meta_.y) / 200.0;
    let run = drift(q, v, time);
    // Rings from where it comes down, and the boil there.
    var wave = 0.0; var boil = 0.0; var ringing = vec2f(0.0);
    if (m.drop.w > 0.0) {
        let half_ = abs(m.drop.z) - 0.3;
        var to = q - m.drop.xy;
        if (m.drop.z > 0.0) { to.x -= clamp(to.x, -half_, half_); } else { to.y -= clamp(to.y, -half_, half_); }
        let d = length(to);
        let wob = noise(q * 2.3 + time * 0.3) * 1.6;
        wave = sin(d * 10.0 - time * 7.0 + wob) * exp(-d * 0.55) * smoothstep(0.3, 0.9, d);
        ringing = to / max(d, 0.01) * cos(d * 10.0 - time * 7.0 + wob) * exp(-d * 0.55) * smoothstep(0.3, 0.9, d);
        boil = (1.0 - smoothstep(0.25, 1.15, d)) * 1.25;
    }
    // Tone: dark where it is deep, light in lines where it runs, white where it breaks.
    let shallow = (1.0 - smoothstep(0.0, 0.42, off)) * 0.9 + (1.0 - smoothstep(0.15, 0.5, deep)) * 0.35;
    var tone = 0.35 + shallow + (run - 0.5) * mix(2.2, 4.4, clamp(length(v) * 0.6 - 0.1, 0.0, 1.0)) + wave * 0.9;
    let froth = max(rush, boil) + (0.32 - off * 3.0) * step(off, 0.1);
    tone += froth * (0.7 + 2.6 * run);
    tone = clamp(floor(tone + (dots - 0.5) * 0.3 + 0.5), 0.0, 4.0);
    var color = water(tone);
    // Near the bank its bed shows.
    if (tone < 1.5) { let bed = vec3f(0.075, 0.062, 0.036) * (0.5 + 0.9 * hash(floor(q * 12.0))); color = mix(color, bed * vec3f(0.55, 0.85, 0.8), floor(clamp(shallow * 0.75, 0.0, 0.7) * 3.0 + dots) / 3.0 * 0.75); }
    let c = u32(m.kind.w);
    let own = pow(vec3f(f32(c >> 16u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0, vec3f(2.2));
    // Something else in it: in patches, drawn out as the water goes.
    var slick = 0.0;
    if (m.meta_.w > 0u) {
        let much = mix(mix(m.slick.x, m.slick.y, u.x), mix(m.slick.z, m.slick.w, u.x), u.y);
        slick = step(1.02 - 0.75 * much, run + 0.3 * noise(q * 4.0 - v * time * 0.5));
        color = mix(color, own * (0.75 + 0.5 * step(2.5, tone)), slick * 0.85);
    }
    let e = 0.09;
    let h = noise(q * 5.0 - v * time * 0.4) ;
    let slope = vec2f(noise((q + vec2f(e, 0.0)) * 5.0 - v * time * 0.4) - h, noise((q + vec2f(0.0, e)) * 5.0 - v * time * 0.4) - h);
    let n = normalize(vec3f(-slope * 0.55 - ringing * 0.22, 1.0));
    var o: Surface;
    // What stands on it lies still, dry and dull, with an edge on every side that nothing lies beyond; and the water breaks there.
    if (m.lid != 0u) {
        let on = vec2i(u * 3.999);
        let to = u * 4.0 - vec2f(on) - 0.5;
        let side = select(vec2i(0, i32(sign(to.y))), vec2i(i32(sign(to.x)), 0), abs(to.x) > abs(to.y));
        let there = lies(m.lid, on + side);
        let near = max(abs(to.x), abs(to.y));
        if (lies(m.lid, on)) {
            let worn = noise(q * 2.6 + 4.0) + 0.35 * hash(floor(q * 16.0));
            var light_ = 1.7 + 0.6 * floor(worn * 4.0) / 3.0;
            if (abs(worn - 0.62) < 0.03) { light_ = 1.1; }
            if (!there && near > 0.26) { light_ = select(0.75, 4.0, side.x + side.y < 0); }
            o.color = vec4f(own * light_, pack_alpha(0.0, 0.0));
            o.shape = pack_shape(vec3f(0.0, 0.0, 1.0), dot(m.at - g.eye.xyz, g.fwd.xyz));
            return o;
        }
        if (there) {
            if (near > 0.36) { color *= 0.45; } else if (near > 0.1 + 0.25 * noise(q * 6.0 - v * time)) { color = mix(color, vec3f(0.85, 0.9, 0.9), 0.6); }
        }
    }
    let gloss = select(select(0.87, 1.0, g.sun.w > 0.5), 0.2, tone > 2.5);
    o.color = vec4f(color, pack_alpha(0.0, gloss));
    o.shape = pack_shape(n, dot(m.at - g.eye.xyz, g.fwd.xyz));
    return o;
}

/// Water in the air: whole at the lip, then in strands, then in drops. What can be seen between them is not water.
@fragment fn falling(m: Mid) -> Surface {
    let time = g.eye.w;
    let side = vec2f(m.drop.y, -m.drop.x);
    let drop = m.z.x - m.z.y;
    let front = m.kind.w > 0.5;
    // Across, in the world's own grains, and down, by how long it has been falling: so it stretches as it goes faster.
    let a = (floor(dot(m.at.xy, side) * FINE) + 0.5) / FINE;
    let fell = (floor((m.z.x - m.at.z) * FINE) + 0.5) / FINE;
    let t = sqrt(clamp(fell / drop, 0.0, 1.0));
    let born = time - t * m.drop.z; // when this water went over the edge
    let sway = 0.05 * sin(born * 2.1) * t;
    let x = a + sway + select(0.0, 0.37, front);
    let u = m.uv.x;
    // Strands stay where they are for a while and wander slowly; what comes down them does not.
    let strand = noise(vec2f(x * 5.0, born * 0.5)) * 0.6 + noise(vec2f(x * 13.0, born * 1.3 + 7.0)) * 0.4;
    let clump = noise(vec2f(x * 8.0 + 3.0, born * 8.0)) * 0.5 + noise(vec2f(x * 17.0, born * 21.0)) * 0.3 + noise(vec2f(x * 24.0, born * 47.0)) * 0.2;
    // Thinner towards its own two edges, but not where it goes on in the next tile.
    let left = select(u, 9.0, (m.meta_.x & 2u) != 0u); let right = select(1.0 - u, 9.0, (m.meta_.x & 1u) != 0u);
    let edge = min(left, right) - 0.06 - 0.2 * noise(vec2f(born * 2.3, 3.0)) - 0.16 * t * noise(vec2f(born * 9.0, 11.0));
    let p = vec2f(floor(dot(m.at.xy, side) * FINE), floor(m.at.z * FINE));
    var body = 0.0;
    if (front) { body = strand * 0.7 + clump * 0.8 - 0.93 + 0.1 * t; }
    else { body = strand * (0.75 + 0.35 * t) + clump * (0.25 + 0.75 * t) - 0.33 - 0.41 * t; }
    body = min(body, edge * 1.4);
    // The foot of it is lost in what it throws up.
    let foot = smoothstep(0.5, 0.0, drop - fell);
    // Where it is thin one sees through it, grain by grain.
    let thin = 1.0 - smoothstep(0.0, 0.13, body);
    if (body < 0.0 || thin * 0.75 > hash(p * vec2f(1.0, 0.25) + floor(time * 10.0) * 0.37) + 0.25 || foot > 0.25 + hash(p + floor(time * 14.0)) * 0.9) { discard; }
    let dots = hash(p + 7.0);
    // Dark and clear in the thick of it, light at the rim of a strand, white in the clumps, whiter the further down.
    var tone = 1.15 + 5.0 * (clump - 0.47) * (0.45 + t) + 0.8 * t * t + 0.8 * thin + select(0.0, 0.5, front) + 0.5 * smoothstep(0.7, 1.0, t);
    tone = clamp(floor(tone + (dots - 0.5) * 0.35 + 0.5), 1.0, 4.0);
    var n = normalize(vec3f(m.drop.xy + side * (noise(vec2f(x * 13.0 + 0.6, born * 0.8)) - noise(vec2f(x * 13.0 - 0.6, born * 0.8))) * 1.1, 0.25));
    if (dot(n, g.eye.xyz - m.at) < 0.0) { n = vec3f(-n.xy, n.z); }
    var o: Surface;
    o.color = vec4f(water(tone) * 0.7, pack_alpha(0.0, 1.0));
    o.shape = pack_shape(n, dot(m.at - g.eye.xyz, g.fwd.xyz));
    return o;
}

/// Rock beside a fall, dark with wet: most beside it and low down, in runs that hang from ledges.
@fragment fn soak(m: Mid) -> Surface {
    let side = vec2f(m.drop.y, -m.drop.x);
    let p = floor(vec2f(dot(m.at.xy, side), m.at.z) * FINE);
    let from_ = abs(m.uv.x - 0.5 + m.drop.z);
    let up = clamp((m.at.z - m.z.w) / max(m.z.z - m.z.w, 0.1), 0.0, 1.4);
    let wide = 1.15 + 0.9 * (1.0 - up);
    let runs = noise(vec2f(p.x * 0.23, p.y * 0.045)) * 0.75 + noise(p * 0.17 + 5.0) * 0.35;
    let k = clamp((1.3 - from_ / wide) * 1.6 + (runs - 0.55) * 1.1 - max(up - 0.95, 0.0) * 5.0, 0.0, 1.0);
    let wet = floor(k * 3.0 + bayer(vec2i(p))) / 3.0;
    if (wet <= 0.0) { discard; }
    var o: Surface;
    o.color = vec4f(mix(vec3f(1.0), vec3f(0.13, 0.17, 0.19), min(wet, 1.0)), 1.0);
    o.shape = vec4f(1.0);
    return o;
}
