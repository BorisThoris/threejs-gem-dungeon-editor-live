use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Stuff};
use std::f32::consts::TAU;

fn polar(a: f32, r: f32, z: f32) -> V { v(a.cosine() * r, a.sine() * r, z) }

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    let open = if act == Act::Open { smooth(0., 1., t) } else { 0. };
    match f {
        // Low broken stone about a hole, black with soot. What is in the hole comes up before it blows, and shoves the lip aside.
        Vent => {
            m.put(mt(BLACK, 0.8).of(Stuff::Ash), Shape::Cyl(0.44, 0.012, 0.), v(0., 0., 0.012));
            for i in 0..9u32 {
                let a = i as f32 * TAU / 9. + 0.2 * (i % 3) as f32;
                let r = 0.27 + 0.02 * (i % 2) as f32 + 0.05 * open;
                m.put(mat(STONE).up(if i % 3 == 0 { -1.6 } else { -0.8 }).of(Stuff::Stone), Shape::Rock(v(0.115, 0.095, 0.075 + 0.02 * (i % 3) as f32), i + 1), polar(a, r, 0.055 + 0.02 * open));
            }
            m.put(mat(FIRE).up(-0.4).glow(0.9).of(Stuff::Slag), ball(0.155 + 0.03 * open, 0.155 + 0.03 * open, 0.05 + 0.13 * open), v(0., 0., 0.045 + 0.02 * open));
            for i in 0..5 { m.put(mt(BLACK, 1.4).of(Stuff::Ash), ball(0.03, 0.03, 0.02), polar(i as f32 * 2.4, 0.33 + 0.02 * i as f32, 0.02)); }
        }
        // Slabs of the wall behind, pushed out by what is behind them; it shows between them, more of it the harder it pushes.
        Bulge => {
            let out = 0.20 * open;
            let slabs = [(-0.44, 0.17, 0.25, 0.20), (0.02, 0.15, 0.25, 0.18), (0.45, 0.20, 0.22, 0.22), (-0.29, 0.55, 0.24, 0.21), (0.22, 0.53, 0.25, 0.20), (-0.44, 0.90, 0.19, 0.18), (-0.04, 0.89, 0.22, 0.18), (0.38, 0.93, 0.21, 0.21), (-0.20, 1.24, 0.21, 0.18), (0.19, 1.28, 0.19, 0.17)];
            // How far off the wall it comes: a belly, and thin where it goes back into it.
            let belly = |x: f32, z: f32| 0.20 - 1.1 * x * x - 0.42 * (z - 0.5f32).raised(2);
            for (i, (x, z, w, h)) in slabs.into_iter().enumerate() {
                let y = belly(x, z);
                m.turn(mat(STONE).up([0., -0.9, 0.3, -0.5][i % 4]).of(Stuff::Stone), block(w, 0.16, h, 0.05), v(x * (1. + 0.18 * open), y - 0.16 + out, z * (1. + 0.08 * open)), pitch([0.10, -0.14, 0.06, -0.08, 0.16][i % 5] * (1. + 1.6 * open)));
                m.put(mat(STONE).up(-1.6).of(Stuff::Stone), Shape::Rock(v(w * 1.05, 0.22, h * 1.05), i as u32 + 4), v(x, (y - 0.45).larger(-0.42), z));
            }
            // The glowing seams on the face are solid crust. When the rock bursts the pieces of that shell
            // fly as clinker. Molten slag pours from behind it along the channel, never as shards of rock.
            let hot = mat(FIRE).up(-0.3).glow(1.).of(Stuff::Clinker);
            for (i, (x, z, w, h)) in [(-0.21, 0.18, 0.03, 0.15), (0.26, 0.20, 0.03, 0.15), (-0.04, 0.54, 0.03, 0.18), (-0.24, 0.90, 0.03, 0.15), (0.18, 0.92, 0.03, 0.16), (0.00, 1.26, 0.03, 0.13), (-0.32, 0.36, 0.18, 0.03), (0.18, 0.345, 0.20, 0.03), (-0.20, 0.735, 0.20, 0.03), (0.26, 0.73, 0.20, 0.03), (-0.14, 1.07, 0.17, 0.03), (0.22, 1.12, 0.16, 0.03)].into_iter().enumerate() {
                let k = 1. + (1.7 + 0.4 * (i % 3) as f32) * open;
                let (a, b) = if w < h { (w * k, h * (1. + 0.1 * open)) } else { (w * (1. + 0.1 * open), h * k) };
                m.put(hot, ball(a, 0.07, b), v(x * (1. + 0.18 * open), belly(x, z) - 0.05 + out, z * (1. + 0.08 * open)));
            }
        }
        // Three blades of it, grown from one foot.
        Shard => {
            let glass = |up: f32| mat(TEAL).up(up).spec(3.).glow(0.35).of(Stuff::Fireglass);
            for (i, (a, lean, h, r)) in [(0.3, 0.05, 0.36, 0.060), (2.3, 0.13, 0.25, 0.048), (4.4, 0.15, 0.19, 0.044)].into_iter().enumerate() { m.limb(glass(0.8 - 0.4 * i as f32), polar(a, 0.03, 0.03), polar(a, lean, h), r, 0.010); }
            m.put(mt(BLACK, 1.6).of(Stuff::Clinker), Shape::Rock(v(0.13, 0.11, 0.05), 2), v(0., 0., 0.03));
        }
        _ => {}
    }
}
