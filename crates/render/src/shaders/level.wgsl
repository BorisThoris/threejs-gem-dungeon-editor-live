// The floor itself: walls, paving, ceilings and water, one instance per rectangle, built once.
struct In {
    @location(0) pos: vec4f, @location(1) size: vec2f, // w: height of the ground the wall stands on
    @location(2) meta_: vec4u, // kind (0 floor, 1 ceiling, 2..5 wall facing east, south, west, north, 6 water), layer, neighbours, spare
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
    switch v.meta_.x {
        case 0u, 6u: { away = e.z < 0.0; } case 1u: { away = e.z > 0.0; }
        case 2u: { away = e.x < 0.0; } case 3u: { away = e.y < 0.0; }
        case 4u: { away = e.x > 0.0; } default: { away = e.y > 0.0; }
    }
    switch v.meta_.x {
        case 2u, 4u: { at.y += c.x * v.size.x; at.z += (1.0 - c.y) * v.size.y; }
        case 3u, 5u: { at.x += c.x * v.size.x; at.z += (1.0 - c.y) * v.size.y; }
        default: { at.x += c.x * v.size.x; at.y += c.y * v.size.y; }
    }
    var o: Mid;
    o.clip = place(at); o.at = at; o.uv = c; o.meta_ = v.meta_; o.size = v.size; o.base = v.pos.w;
    if (away) { o.clip = vec4f(0.0, 0.0, 0.0, 1.0); }
    return o;
}
/// Dark gathers where surfaces meet.
fn nook(d: f32, depth: f32) -> f32 { return mix(depth, 1.0, smoothstep(0.0, 0.6, d)); }
fn ripple(p: vec2f, t: f32) -> f32 { return noise(p + vec2f(t * 0.7, t * 0.2)) + noise(p * 1.9 - vec2f(t * 0.5, t * 0.6)) * 0.5; }

@fragment fn fs(m: Mid) -> Surface {
    let kind = m.meta_.x; let by = m.meta_.z; let time = g.eye.w;
    let layer = i32(m.meta_.y);
    let wall = kind >= 2u && kind <= 5u;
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
    // Both are sampled whatever the kind: derivatives must not depend on a branch.
    // A surface seen edge-on is squeezed one way only. Picking the detail by the squeezed way smears it into streaks; by
    // the other, at most twice as fine, it stays crisp, as a card's anisotropic filtering would but without blurring the texels.
    let fg = squeeze(dpdx(flat_uv), dpdy(flat_uv));
    let wg = squeeze(dpdx(wall_uv), dpdy(wall_uv));
    let fc = textureSampleGrad(flat_color, chunky, flat_uv, layer, fg[0], fg[1]); let fa = textureSampleGrad(flat_aux, chunky, flat_uv, layer, fg[0], fg[1]);
    let wc = textureSampleGrad(wall_color, chunky, wall_uv, layer, wg[0], wg[1]); let wa = textureSampleGrad(wall_aux, chunky, wall_uv, layer, wg[0], wg[1]);
    var color = select(fc.rgb, wc.rgb, wall);
    let aux = select(fa, wa, wall);
    var t = vec3f(aux.rg * 2.0 - 1.0, 0.0);
    t.z = sqrt(max(1.0 - dot(t.xy, t.xy), 0.0));
    var n = normalize(side * t.x + top * t.y + out_ * t.z);
    var glow = aux.a; var gloss = 0.06;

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
        color *= mix(0.72, 1.0, smoothstep(0.0, 0.7, d));
    }
    if (kind == 1u) { color *= 0.8; }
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
    }
    var o: Surface;
    o.color = vec4f(color, pack_alpha(glow, gloss));
    o.shape = pack_shape(n, dot(m.at - g.eye.xyz, g.fwd.xyz));
    return o;
}

/// Screen derivatives of a texture place, the longer cut to twice the shorter, and both a little sharper.
fn squeeze(dx: vec2f, dy: vec2f) -> array<vec2f, 2> {
    let lx = length(dx);
    let ly = length(dy);
    let most = 2.0 * max(min(lx, ly), 1e-8);
    return array<vec2f, 2>(dx * min(1.0, most / max(lx, 1e-8)) * 0.76, dy * min(1.0, most / max(ly, 1e-8)) * 0.76);
}
