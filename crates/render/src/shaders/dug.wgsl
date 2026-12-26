// Each face is an actual exposed stratum or falling block, with the bank colour in ends.rgb.
// Loose material already emits grains in the simulation. Nothing here moves on a render clock.
@fragment fn fs_dug(m: Mid) -> Surface {
    let sky = u32(m.ends.w * 255.0 + 0.5) == 7u;
    let color = vec4f(to_linear(m.ends.rgb), pack_alpha(select(0.0, 1.0, sky), 0.02));
    return Surface(color, pack_shape(faces(m.real), dot(m.real - g.eye.xyz, g.fwd.xyz)));
}
