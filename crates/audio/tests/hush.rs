//! What an empty place gives back, and what falls in it.

use gem_audio::answers::{faces, rooms, tuned};
use gem_audio::scene::{Ears, listen};
use gem_audio::voice::HERE;
use gem_audio::{Audio, Cmd, Scene};
use gem_core::map::{Biome, Floor, OPAQUE, Options, RoomKind, Tile};
use gem_core::{Ev, View, World, tuning::DT};

/// Plain rooms of a biome on real floors. What the hill is like decides which biomes it has: if the seeds that are asked show too few of
/// one, the next ones are asked as well.
fn some(b: Biome) -> Vec<(Floor, usize)> {
    let mut all = plain(b, gem_asked::seeds(10));
    for s in 10..60 { if all.len() > 3 { break; } all.extend(plain(b, s..s + 1)); }
    all
}
fn plain(b: Biome, seeds: impl Iterator<Item = u32>) -> Vec<(Floor, usize)> {
    seeds.flat_map(|s| (1..=3).map(move |d| Floor::generate(s, d, Options::default()))).flat_map(|f| { let r: Vec<usize> = (0..f.rooms.len()).filter(|r| f.rooms[*r].biome == b && f.rooms[*r].kind == RoomKind::Normal).collect(); r.into_iter().map(move |r| (f.clone(), r)) }).collect()
}
#[test]
fn a_room_answers_by_its_walls() {
    let mean = |b| { let all: Vec<[f32; 3]> = some(b).iter().map(|(f, r)| { let a = rooms(f)[*r]; assert!(a.dies.iter().all(|t| (0.05..30.).contains(t)) && a.much.is_finite(), "{a:?}"); let t = tuned(&a); [t.low, t.t60, t.wet] }).collect(); let n = all.len() as f32; assert!(n > 3.); std::array::from_fn::<f32, 3, _>(|k| all.iter().map(|a| a[k]).sum::<f32>() / n) };
    let [wood, stone, moss, tank, ember, bone] = [Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone].map(mean);
    eprintln!("low, middle, wet: timber {wood:.2?} stone {stone:.2?} moss {moss:.2?} cistern {tank:.2?} ember {ember:.2?} bone {bone:.2?}");
    assert!(wood[1] < stone[1] * 0.7 && moss[1] < stone[1] * 0.8 && tank[1] > wood[1] * 1.8);
    // Boards keep what is low, and moss what is high: the one sounds thin, the other dull.
    assert!(wood[0] / wood[1] < moss[0] / moss[1]);
}
#[test]
fn a_door_that_opens_takes_some_of_it_away() {
    let mut tried = 0;
    for (f, r) in some(Biome::Stone) {
        // Doors are shut when a world begins, not in the plan of its floor.
        let f = World::lab_on(f).floor;
        let Some(d) = f.doors.iter().find(|d| d.tiles().any(|t| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|o| f.room_of((t.0 + o.0) as f32 + 0.5, (t.1 + o.1) as f32 + 0.5) == r as i32)) && d.tiles().all(|t| f.flags[(t.1 * f.w + t.0) as usize] & OPAQUE != 0)) else { continue };
        let tiles: Vec<usize> = d.tiles().map(|t| (t.1 * f.w + t.0) as usize).collect();
        let mut open = f.clone();
        for i in tiles { open.flags[i] &= !OPAQUE; }
        let (shut, open) = (rooms(&f)[r].dies[1], rooms(&open)[r].dies[1]);
        assert!(open < shut, "{open} {shut}");
        tried += 1;
    }
    assert!(tried > 3, "{tried}");
}
#[test]
fn the_nearest_wall_answers_first_and_from_its_own_side() {
    let f = Floor::lab(5);
    let r = &f.rooms[0];
    let (x, y) = (r.x as f32 + 1.5, r.y as f32 + r.h as f32 * 0.5 + 0.01);
    let all = faces(&f, x, y);
    assert!(all.windows(2).all(|w| w[0].late <= w[1].late || w[1].left == [0.; 3]));
    let west = all.iter().filter(|e| e.left[1] > 0. && !e.from.is_nan()).min_by(|a, b| a.late.total_cmp(&b.late)).expect("walls");
    assert!((west.from.abs() - std::f32::consts::PI).abs() < 0.01, "{west:?}");
}

const SR: f32 = 48000.;
fn drip(on: usize) -> Vec<f32> {
    let mut a = Audio::new(SR, 3);
    a.apply(Cmd::Scene(Scene { live: true, music: 0., ..Scene::empty() }));
    let mut b = vec![0.; SR as usize];
    a.render(&mut b);
    // Of water, and of the middle size.
    a.apply(Cmd::Play { ev: Ev::Drip, n: (on | (gem_matter::Stuff::Water as usize) << 7 | 8 << 14) as f32, at: HERE });
    a.render(&mut b);
    b
}
/// What tells where one stands must come through a telephone.
#[test]
fn a_drop_says_what_it_fell_on_and_small_speakers_have_it() {
    // What is left when a corner at 400 Hz has taken the low.
    let over = |x: &[f32]| { let (mut low, mut sum) = (0., 0.); for v in x.iter().step_by(2) { low += (v - low) * (1. - (-std::f32::consts::TAU * 400. / SR).exp()); sum += (v - low) * (v - low); } sum };
    for s in [gem_matter::Stuff::Water, gem_matter::Stuff::Stone, gem_matter::Stuff::Wood, gem_matter::Stuff::Iron, gem_matter::Stuff::Cloth] {
        let b = drip(s as usize);
        let all: f32 = b.iter().step_by(2).map(|v| v * v).sum();
        assert!(all > 0. && over(&b) > all * 0.5, "{s:?}: {} of {all}", over(&b));
        for o in [gem_matter::Stuff::Water, gem_matter::Stuff::Stone, gem_matter::Stuff::Cloth] { if o != s { assert_ne!(drip(o as usize), b); } }
    }
}
/// What the ears make of a real place: all of it finite, and with echoes.
#[test]
fn every_place_can_be_listened_to() {
    for b in [Biome::Cistern, Biome::Timber] {
        for (f, r) in some(b).into_iter().take(4) {
            let i = (0..f.tiles.len()).find(|&i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Floor).expect("floor");
            let mut w = World::lab_on(f);
            (w.player.x, w.player.y) = ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
            let s = listen(&w, View::default(), &mut Ears::default(), DT);
            assert!(s.room.t60 > 0.1 && s.room.t60 <= 3.5 && (0. ..=0.8).contains(&s.room.wet) && s.room.low > 0.1 && s.room.damp.is_finite(), "{:?}", s.room);
            assert!(s.taps.iter().all(|t| t.gain.is_finite() && t.pan.abs() <= 1. && t.late < 0.3) && s.taps.iter().filter(|t| t.gain > 0.).count() >= 3, "{:?}", s.taps);
        }
    }
}
