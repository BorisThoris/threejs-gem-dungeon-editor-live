use gem_audio::{*, voice::HERE, patches};
use gem_core::Ev;
fn one(ev: Ev, n: f32, biome: u8) -> (f32, f32) {
    let (mut p, mut e) = (0f32, 0f32);
    for s in 1..=6 {
        let mut a = Audio::new(48000., s);
        a.apply(Cmd::Scene(Scene { live: true, music: 0., biome, room: scene::room(1, 80.), ..Scene::empty() }));
        let mut b = vec![0.; 48000]; a.render(&mut b);
        a.apply(Cmd::Play { ev, n, at: HERE });
        let mut b = vec![0.; 48000]; a.render(&mut b);
        p += b.iter().fold(0f32, |a, x| a.max(x.abs())) / 6.; e += (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt() / 6.;
    }
    (p, e)
}
use gem_audio::touch::*;
use gem_matter::Stuff;
fn main() {
    let on = [Stuff::Wood, Stuff::Stone, Stuff::Cloth, Stuff::Water, Stuff::Ash, Stuff::Bone];
    for b in 0..6 { for r in [0.25, 0.85] { println!("Step biome {b} run {r}: {:?}", one(Ev::Step, Touch { on: on[b], state: if b == 0 { State::Hollow } else { State::Whole }, size: 0.45, force: r, ..Touch::default() }.pack(), b as u8)); } }
    let t = Touch { by: Stuff::Iron, ..Touch::default() };
    println!("DoorFall {:?}", one(Ev::DoorFall, Touch { on: Stuff::Wood, size: 0.75, force: 1., ..t }.pack(), 1));
    for ev in [Ev::WallFall, Ev::RoofFall, Ev::Hit, Ev::Splash, Ev::PillarGives] { println!("{ev:?}: {:?}", one(ev, 1., 1)); }
    println!("Smash {:?}", one(Ev::Smash, Touch { on: Stuff::Wood, state: State::Hollow, size: 0.5, force: 1., ..t }.pack(), 1));
    println!("WardenStep {:?}", one(Ev::WardenStep, Touch { size: 0.85, force: 0.6, mail: 1., ..t }.pack(), 1));
    println!("Tread bone {:?}", one(Ev::Tread, Touch { by: Stuff::Bone, size: 0.45, force: 0.4, ..t }.pack(), 1));
    println!("Tread rat {:?}", one(Ev::Tread, Touch { by: Stuff::Flesh, size: 0., force: 0.4, ..t }.pack(), 1));
    println!("Tread drag {:?}", one(Ev::Tread, Touch { by: Stuff::Bone, state: State::Dragged, size: 0.45, force: 0.4, ..t }.pack(), 1));
    println!("Clang sword {:?}", one(Ev::Clang, Touch { size: 0.35, force: 0.5, ..t }.pack(), 1));
    for (on, state) in [(Stuff::Stone, State::Whole), (Stuff::Wood, State::Hollow), (Stuff::Wood, State::Whole), (Stuff::Iron, State::Whole)] { for f in [0.35, 0.95] { println!("Chip {on:?} {f}: {:?}", one(Ev::Chip, Touch { on, state, size: 0.55, force: f, ..t }.pack(), 1)); } }
    for s in [Stuff::Stone, Stuff::Wood, Stuff::Gem, Stuff::Ice] { println!("Groan {s:?} {:?}", one(Ev::Groan, patches::much(s as usize as f32, 0.8), 1)); }
    for n in [0.5, 0.95, 1.5, 1.95] { println!("Clink {n}: {:?}", one(Ev::Clink, n, 1)); }
}
