use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Stuff, Zone};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Half as wide as it is, and half as high: a head taller than whoever is in it.
const WIDE: f32 = 0.45;
const HIGH: f32 = 0.98;
fn ice(up: f32, glow: f32) -> Mat { mat(BLUE).up(up).spec(1.4).glow(glow).of(Stuff::Ice) }

pub fn build(m: &mut Model, f: Figure, _: Act, _: f32) {
    use Figure::*;
    match f {
        // Clear ice is mostly not there. What is seen of it is its edges, the cracks, and flaws that hang in the faces; between
        // them one looks in, at whoever it is.
        Icefast => {
            let (w, h) = (WIDE, HIGH);
            let corner = |k: u32, up: f32| { let j = hash(k * 5 + 1) * 0.07; let (x, y) = [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)][k as usize % 4]; v(x * (w - j - 0.05 * up), y * (w - j * 0.6 - 0.05 * up), 0.) };
            let top = |k: u32| corner(k, 1.) + v(0., 0., 2. * h - 0.16 * hash(k + 40));
            // By its corners it hangs together, so it does not go for one hole in a face.
            m.on(Zone::Heart);
            for k in 0..4 {
                let foot = corner(k, 0.);
                m.limb(ice(0.5, 0.1), foot, top(k), 0.083, 0.069).join_limb(0., ice(1.0, 0.12), top(k), top(k + 1), 0.045, 0.045).join_limb(0., ice(0.1, 0.08), foot + v(0., 0., 0.05), corner(k + 1, 0.) + v(0., 0., 0.05), 0.07, 0.07);
            }
            m.on(Zone::Torso);
            // Flaws, thick by the edges and thin in the middle.
            for side in 0..4u32 {
                m.within(V::default(), yaw(side as f32 * FRAC_PI_2), |m| {
                    let mut first = true;
                    for j in 0..12u32 { for i in 0..6u32 {
                        let (u, z) = ((i as f32 + 0.5) / 6. * 2. - 1., (j as f32 + 0.5) / 12.);
                        let edge = u.abs().larger((z * 2. - 1.).abs()).raised(2);
                        if hash(side * 97 + j * 13 + i * 7 + 3) > 0.10 + 0.55 * edge { continue; }
                        let s = 0.045 + 0.035 * hash(side * 31 + j + i * 17);
                        let (mat, shape, p) = (ice(1.6 * hash(i * 3 + j * 5 + side), 0.08), block(0.012, s, s * 1.2, 0.005), v(w - 0.03, u * (w - 0.08), z * 1.8 + 0.04));
                        if std::mem::take(&mut first) { m.put(mat, shape, p); } else { m.join(0., mat, shape, p); }
                    } }
                    // A crack from one edge most of the way to the other.
                    let mut a = v(w - 0.02, -w + 0.06, 0.5 + 0.9 * hash(side + 60));
                    for k in 0..5u32 { let b = a + v(0., 0.13, 0.26 * hash(side * 11 + k + 70) - 0.09); m.limb(ice(2.0, 0.25), a, b, 0.012, 0.010); a = b; }
                });
            }
            // Rime on the top of it, and what has run down and frozen again about its foot.
            m.put(ice(1.2, 0.1), Shape::Rock(v(w * 0.98, w * 0.98, 0.09), 5), v(0., 0., 2. * h - 0.10));
            for k in 0..9u32 { let a = k as f32 * TAU / 9.; let r = 0.44 + 0.08 * hash(k + 9); m.put(ice(0.1 + 1.4 * hash(k + 20), 0.06), Shape::Rock(v(0.13, 0.12, 0.05 + 0.07 * hash(k)), k + 2), v(a.cosine() * r, a.sine() * r, 0.03)); }
        }
        // A strongbox no bigger than a loaf, on its side in the mud, with the ice grown half over it.
        Sunk => {
            m.within(v(0., 0., 0.045), pitch(0.08), |m| {
                m.put(mat(WOOD).up(-0.2), block(0.20, 0.14, 0.045, 0.012), V::default()).join(0., BRASS.up(1.), block(0.03, 0.146, 0.051, 0.01), v(-0.11, 0., 0.)).join(0., BRASS.up(1.), block(0.03, 0.146, 0.051, 0.01), v(0.11, 0., 0.)).join(0., BRASS.up(2.).glow(0.5), block(0.035, 0.03, 0.06, 0.01), v(0., 0.03, 0.));
            });
            for (k, (x, y)) in [(0.27, 0.13), (0.33, -0.02), (0.24, -0.18), (-0.27, 0.16)].into_iter().enumerate() { m.turn(BRASS.up(2.).glow(0.4), Shape::Cyl(0.035, 0.010, 0.), v(x, y, 0.012), pitch(0.2 * k as f32)); }
            for k in 0..7u32 { let a = k as f32 * TAU / 7. + 0.4; let r = 0.12 + 0.12 * hash(k + 3); m.put(ice(-0.6 + 1.2 * hash(k), 0.05), Shape::Rock(v(0.10 + 0.05 * hash(k + 5), 0.09, 0.018), k), v(a.cosine() * r, a.sine() * r * 0.8, 0.095 - 0.12 * r)); }
        }
        _ => {}
    }
}
