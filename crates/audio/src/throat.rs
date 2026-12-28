//! What a voice is, as far as the body it comes out of decides it: how big, of what, how much of it is left and how it feels.
//! Nothing in here asks who it is. A living one of flesh is the throat all others are told from.

use gem_core::{Mob, Player, World};
use gem_core::ether::Body;
use gem_core::rng::hash;
use gem_matter::ring::Timbre;
use gem_matter::{Figure, Stuff, Zone, plan};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Throat {
    /// The middle of the voice in Hz, and how far the hollows of the mouth lie over those of a grown man.
    pub pitch: f32, pub mouth: f32,
    /// How fast it speaks and how far its tune goes, 1 for most.
    pub pace: f32, pub lively: f32,
    /// 0 a murmur, 0.5 talk, 1 a shout.
    pub push: f32, /// Breath that gets past the voice, 0 to 1. Whoever has no lungs has none.
    pub breath: f32,
    /// How much of the voice is one thing knocking on another instead of flesh that swings, 0 to 1.
    pub knock: f32, /// Every other swing of it fails: a growl, 0 to 1.
    pub rough: f32, /// It shakes, 0 to 1: fear, age, or a wound.
    pub shakes: f32,
    /// What the head and the chest are made of, and how much of the voice rings in that.
    pub of: Stuff, pub rings: f32, /// How big what rings is, 1 for a grown man's chest.
    pub size: f32,
    /// How soft the inside of the mouth is: what is hard rings sharper. 1 for flesh.
    pub damps: f32, /// How deep the voice reaches, as the corner under which there is nothing, in Hz.
    pub floor: f32,
    /// Iron or cloth in front of the mouth, water in the throat, holes in the chest, ether anywhere: 0 to 1 each.
    pub mask: f32, pub wet: f32, pub holes: f32, pub ether: f32,
    /// Which of its kind it is.
    pub seed: u32,
    /// Whose body it is, and how many semitones over what is usual for one like that.
    pub who: Figure, pub up: f32 }
impl Throat {
    pub const MAN: Throat = Throat { who: Figure::Smith, up: 0., pitch: 112., mouth: 1., pace: 1., lively: 1., push: 0.5, breath: 0.12, knock: 0., rough: 0., shakes: 0., of: Stuff::Flesh, rings: 0.12, size: 1., damps: 1., floor: 50., mask: 0., wet: 0., holes: 0., ether: 0.12, seed: 0 };
}
impl Default for Throat { fn default() -> Self { Self::MAN } }

/// How somebody feels, each 0 to 1, as far as a voice gives it away.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Feels { pub afraid: f32, pub tired: f32, pub hurt: f32, /// Above 0 it speaks up, below 0 it speaks low: -1 to 1.
    pub raised: f32 }

/// A grown man: how wide he is times how high, what his grains weigh, and one of them.
const MAN: (f32, f32, f32) = (2.1, 1770., 0.42);
/// Semitones that one of a kind may lie over or under the middle of it, and how much of that is in the length of the throat.
const UNLIKE: f32 = 5.6;
const LONGER: f32 = 0.3;
/// The middle of a voice and the shortness of a mouth between which a tune can be followed.
const TUNES: ((f32, f32), (f32, f32)) = ((52., 420.), (0.5, 1.9));

/// Where one of a kind lies among the others, -1 to 1, and always in the same place.
fn lies(seed: u32) -> f32 {
    let x = seed ^ 0x7e0c;
    let x = (x ^ x >> 15).wrapping_mul(0x2c1b_3c6d);
    let x = (x ^ x >> 12).wrapping_mul(0x297a_2d39);
    ((x ^ x >> 15) >> 8) as f32 / 8388608. - 1.
}

impl Throat {
    /// The throat of a figure, by its grains: those that `body` still holds and what they are now, or else as it was made.
    /// `seed` says which of its kind it is.
    pub fn of(f: Figure, body: Option<&Body>, seed: u32) -> Throat {
        let p = plan(f);
        let skin = body.map(|b| &b.skin[..]).filter(|s| s.len() == p.slots.len());
        let headed = p.slots.iter().any(|s| s.zone == Zone::Head);
        // Of all of it, of the head and of the chest: how many grains there were and are, and of what.
        let (mut n, mut head, mut chest) = ([0f32; Stuff::ALL.len()], [0f32; Stuff::ALL.len()], [0f32; Stuff::ALL.len()]);
        let (mut were, mut are, mut heavy, mut own) = ([0f32; 2], [0f32; 2], 0., 0.);
        for (i, s) in p.slots.iter().enumerate() {
            let of = match s.zone { Zone::Head => 0, Zone::Heart | Zone::Torso => 1, _ if headed => continue, Zone::Held | Zone::Loose => continue, _ => 1 };
            own += 1.;
            were[of] += 1.;
            let stuff = match skin { Some(skin) if !skin[i].held => continue, Some(skin) => skin[i].stuff, None => s.stuff };
            are[of] += 1.;
            heavy += stuff.heft();
            n[stuff as usize] += 1.;
            if of == 0 { head[stuff as usize] += 1.; } else { chest[stuff as usize] += 1.; }
        }
        let share = |of: &[f32], what: &dyn Fn(Stuff) -> bool| { let all: f32 = of.iter().sum(); if all > 0. { Stuff::ALL.iter().filter(|s| what(**s)).map(|s| of[*s as usize]).sum::<f32>() / all } else { 0. } };
        // Cloth is worn, whatever the blueprint says of it, and says nothing of what is under it.
        let bare = |s: Stuff| !matches!(s, Stuff::Cloth | Stuff::Ash);
        let flesh = |s: Stuff| matches!(s, Stuff::Flesh | Stuff::Blood);
        let lives = gem_core::smoke::breathes(f) || share(&head, &flesh) > 0.08;
        let hard = |s: Stuff| s.ring().hard > 0.35;
        // What a chest is of rings; if it is of nothing that does, the head does.
        let most = |of: &[f32]| Stuff::ALL.iter().copied().filter(|s| bare(*s) && of[*s as usize] > 0.).max_by(|a, b| (of[*a as usize] * (0.1 + a.ring().hard)).total_cmp(&(of[*b as usize] * (0.1 + b.ring().hard))));
        let of = if lives { Stuff::Flesh } else { most(&chest).or_else(|| most(&head)).unwrap_or(Stuff::Cloth) };
        let r = of.ring();
        let runs = share(&chest, &|s| s.row().flow.is_some());
        let solid = share(&chest, &hard).max(share(&head, &hard));
        // Big ones are low, and of two as big the heavier is lower. Wings are wide and say nothing of the chest between them.
        let weight = heavy / are.iter().sum::<f32>().max(1.);
        let size = (p.size.0.min(p.size.1 * 1.5) * p.size.1.max(p.size.0 * 0.3) / MAN.0).max(1e-3).powf(0.4) * (weight * own / MAN.1).max(1e-4).powf(0.12);
        let lie = lies(seed) * UNLIKE;
        let left = |i: usize| if were[i] > 0. { are[i] / were[i] } else { 1. };
        // A helm is before the mouth; whoever is all iron has no other face.
        let helm = if of.ring().timbre == Stuff::Iron.ring().timbre { 0.3 } else { share(&head, &|s| s == Stuff::Iron || s == Stuff::Gold) * 0.55 };
        let damp = body.map_or(0., |b| b.dampness()[0]);
        // What shines by itself sings by itself, and so does glass.
        let sings = |s: Stuff| if matches!(s.ring().timbre, Timbre::Glass | Timbre::Crystal) { 1. } else { s.row().glow as f32 / 170. };
        // What has no life of its own and walks is moved by nothing else.
        let bright = Stuff::ALL.iter().map(|s| n[*s as usize] * sings(*s).min(1.)).sum::<f32>() / n.iter().sum::<f32>().max(1.);
        Throat {
            who: f, up: lie * 0.45,
            pitch: 134. * size.powf(-1.3) * (weight / MAN.2).clamp(0.3, 6.).powf(-0.18) * (1. - 0.5 * (r.grit - 0.3).max(0.) * r.hard) * (lie / 12.).exp2(),
            mouth: (lie * LONGER / 12.).exp2() / size,
            pace: (1.06 - 0.06 * size).clamp(0.8, 1.1), lively: if lives { 1.25 } else { 1.1 }, push: 0.5,
            breath: if lives { 0.12 } else { (0.75 - 1.5 * solid - runs).clamp(0., 0.75) },
            knock: if lives { 0. } else { (0.62 * r.hard + 0.35 * r.grit) * (1. - runs) * solid.min(1.) }, rough: 0., shakes: 0.,
            of, rings: if lives { 0.12 } else { 0.10 + 0.34 * r.hard * (1. - 0.6 * runs) }, size,
            damps: (1. + 0.6 * r.grit - 0.25 * r.hard + 0.5 * runs).clamp(0.7, 1.6),
            // Bone, wood and glass have no lungs under them to give a voice a floor.
            floor: if lives || runs > 0.3 { 50. } else { (170. / size * (1. - 0.5 * (weight / 3.).min(1.))).clamp(50., 400.) },
            mask: helm, wet: (runs * 0.8 + 0.5 * damp).min(1.), holes: 1. - left(0).min(left(1)), ether: (if lives { 0.14 } else { 0.38 } + 1.6 * bright).min(1.), seed,
        }
    }
    /// As it feels just now.
    pub fn feels(self, f: Feels) -> Throat {
        let up = 2.6 * f.afraid + 1.2 * f.hurt - 1.2 * f.tired + if f.raised > 0. { 3.6 * f.raised } else { 1.2 * f.raised };
        Throat {
            up: self.up + up, pitch: self.pitch * (up / 12.).exp2(), pace: self.pace * (1. + 0.10 * f.afraid - 0.12 * f.tired - 0.05 * f.hurt),
            lively: self.lively * (1. + 0.25 * f.afraid + 0.3 * f.raised.max(0.) - 0.4 * f.tired - 0.25 * (-f.raised).max(0.)),
            push: (self.push + 0.36 * f.raised - 0.16 * f.tired - 0.06 * f.afraid).clamp(0.05, 1.),
            breath: if self.breath > 0. { (self.breath + 0.3 * f.afraid + 0.25 * f.tired + 0.2 * f.hurt + 0.2 * (-f.raised).max(0.)).min(1.) } else { 0. },
            shakes: (self.shakes + 0.7 * f.afraid + 0.4 * f.hurt).min(1.), rough: (self.rough + 0.25 * f.hurt).min(1.), ..self
        }
    }
    /// Whoever speaks keeps to this, however big it is: over and under it a tune is lost.
    pub fn speaking(self) -> Throat {
        let ((low, high), (long, short)) = TUNES;
        Throat { pitch: self.pitch.clamp(low, high), mouth: self.mouth.clamp(long, short), ..self }
    }
    /// Of a creature that stands there, with what it has gone through. One with a name keeps the voice that goes with it.
    pub fn mob(m: &Mob, name: Option<&str>) -> Throat {
        let hurt = if m.max_hp > 0 { 1. - (m.hp as f32 / m.max_hp as f32).clamp(0., 1.) } else { 0. };
        Throat::of(m.figure(), Some(&m.body), name.map_or(m.id.wrapping_mul(0x9e37_79b1), hash)).feels(Feels { afraid: m.soul.afraid.clamp(0., 1.), tired: m.soul.tired.clamp(0., 1.) * 0.7, hurt: hurt * 0.8, raised: 0. })
    }
    /// Of whoever goes down.
    pub fn player(w: &World, p: &Player) -> Throat {
        let hurt = 1. - (p.lives as f32 / p.max_lives.max(1) as f32).clamp(0., 1.);
        let f = gem_core::seen::figure(w.delver);
        Throat::of(f, None, hash(&format!("{f:?}"))).feels(Feels { hurt: hurt * 0.7, ..Feels::default() })
    }
}
