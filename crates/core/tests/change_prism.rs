//! Crystal that dresses itself in what is spilt: what feeds it, what starves it, and what takes its plates off again.

use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::{Stuff, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
const AT: (f32, f32) = (9.5, 6.);

fn with(kind: MobKind) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(kind, AT.0, AT.1);
    (w.player.x, w.player.y) = (3.5, 11.);
    pin(&mut w, 0.2);
    w
}
fn prism() -> World { with(MobKind::Prism) }
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
/// It stands where it is put, and can do nothing about it, but is awake.
fn hold(w: &mut World) { for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).take(1) { (m.x, m.y) = AT; m.set(Mode::Chase); m.timer = 9.; } }
fn pin(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { hold(w); step(w, Input::default()); } }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn said(w: &World, n: f32) -> usize { w.events.iter().filter(|x| x.kind == Ev::Shiver && x.n == n).count() }
fn wield(w: &mut World, a: Weapon) { w.equip(a); for _ in 0..60 { hold(w); step(w, Input::default()); } }
/// So much loose ether round it, `r` off, as blows would leave it.
fn spill(w: &mut World, n: usize, r: f32) {
    for k in 0..n { let a = k as f32 * 2.4; let r = r * (0.6 + 0.4 * (k % 7) as f32 / 7.); w.lab_spilt(Stuff::Blood, AT.0 + a.cos() * r, AT.1 + a.sin() * r, 0.01); }
}
/// Every plate it has room for.
fn suited() -> World { thread_local! { static ONE: World = { let mut w = prism(); suit(&mut w); w }; } ONE.with(Clone::clone) }
fn suit(w: &mut World) { for _ in 0..12 { if w.mobs[0].armour() >= 1. { break; } spill(w, 200, 1.); (w.player.x, w.player.y) = (3.5, 11.); pin(w, 5.); } assert_eq!(w.mobs[0].plates(), 6); w.mobs[0].hp = w.mobs[0].max_hp; w.grains.clear(); *w = tidy(std::mem::replace(w, World::lab(5))); }
/// The same one, in a room where nothing has been spilt.
fn tidy(mut w: World) -> World { let mut to = World::lab(5); to.mobs.clear(); std::mem::swap(&mut to.mobs, &mut w.mobs); to }
fn naked(w: &mut World) { let m = &mut w.mobs[0]; m.body = m.body.clone(); m.strip(&[Zone::Loose]); }
fn blow(w: &mut World, off: (f32, f32), pitch: f32) -> i32 { blow_on(w, off, pitch, None) }
/// The same, while it looks that way.
fn blow_on(w: &mut World, off: (f32, f32), pitch: f32, face: Option<f32>) -> i32 {
    (w.player.x, w.player.y, w.player.ready_at) = (AT.0 + off.0, AT.1 + off.1, 0.);
    let had = w.mobs[0].hp;
    let aim = Some((-off.1).atan2(-off.0));
    for k in 0..60 { for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).take(1) { (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; m.face = face.unwrap_or(m.face); } step(w, Input { attack: k == 0, pitch, aim, ..Default::default() }); }
    had - w.mobs.first().map_or(0, |m| m.hp)
}
fn blows(a: Weapon, mut w: World) -> u32 { wield(&mut w, a); fells(a, w, None) }
/// How many it takes while it looks that way all along.
fn blows_on(a: Weapon, mut w: World, face: f32) -> u32 {
    w.equip(a);
    for _ in 0..60 { hold(&mut w); w.mobs[0].face = face; step(&mut w, Input::default()); }
    fells(a, w, Some(face))
}
fn fells(a: Weapon, mut w: World, face: Option<f32>) -> u32 {
    let d = if a.info().balls > 0 { 3. } else { 1.2 };
    for n in 1..=60 { w.player.charges = 9; blow_on(&mut w, (0., d), [-0.12, 0., -0.25][n as usize % 3], face); if w.mobs.iter().all(|m| m.mode == Mode::Dead || m.gone) { return n; } }
    60
}
fn stripped() -> World { let mut w = prism(); naked(&mut w); w }

#[test]
#[ignore = "a measurement"]
fn how_many_blows() {
    for a in Weapon::MADE { println!("{a:?}: as met {}, bare {}, in all its plates {}", blows(*a, prism()), blows(*a, stripped()), blows(*a, suited())); }
    // What it would be with more or less life in it.
    let tough = |mut w: World, hp: i32| { (w.mobs[0].hp, w.mobs[0].max_hp) = (hp, hp); w };
    for hp in 5..=11 { println!("{hp} lives, as met: {:?}; bare {:?}; in all its plates {:?}", Weapon::MADE.iter().map(|a| blows(*a, tough(prism(), hp))).collect::<Vec<_>>(), Weapon::ALL.iter().map(|a| blows(*a, tough(stripped(), hp))).collect::<Vec<_>>(), Weapon::ALL.iter().map(|a| blows(*a, tough(suited(), hp))).collect::<Vec<_>>()); }
    println!("a Bonehand, sword {}", blows(Weapon::Sword, with(MobKind::Bonehand)));
}

// ------------------------------------------------------------ growing
#[test]
fn it_is_met_with_two_plates_and_is_worth_no_less() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(MobKind::Prism, AT.0, AT.1);
    (w.player.x, w.player.y) = (3.5, 11.);
    let had = all(&w);
    pin(&mut w, 1.);
    assert_eq!(w.mobs[0].plates(), 2);
    assert!((all(&w) - had).abs() < 0.01, "{had} {}", all(&w));
}

/// Plate by plate, out of what lies about; from nothing, nothing.
#[test]
fn it_grows_plates_out_of_what_is_spilt() {
    let grown = |n: usize| {
        let mut w = prism();
        spill(&mut w, n, 1.8);
        let had = all(&w);
        pin(&mut w, 8.);
        assert!((all(&w) - had).abs() < 0.05, "worth goes with the grain: {had} {}", all(&w));
        let m = &w.mobs[0];
        let p = plan(m.figure());
        // Everything worn is crystal, whatever it was.
        assert!(p.slots.iter().zip(&m.body.skin).all(|(s, k)| !s.worn || !k.held || k.stuff == Stuff::Gem));
        // One after another: what is there is whole plates, and one that is on its way.
        let sizes = m.plates_full();
        (m.plates(), sizes, said(&w, tuning::changes::prism::GROWN))
    };
    let (much, none) = (grown(450), grown(0));
    assert!(much.1.1 <= 1 && much.1.0 >= 4 && much.2 == much.1.0 - 2, "one after another: {much:?}");
    assert_eq!(none, (2, (2, 0), 0));
}

/// The lantern's beam holds them, eyes take them, Draw takes them: what is left for it is less each time.
#[test]
fn whoever_has_the_ether_first_starves_it() {
    let worn = |how: u32| {
        let mut w = prism();
        w.player.ether = 5.;
        spill(&mut w, 450, 1.6);
        (w.player.lamp_up, w.player.oil) = (how == 1, 100.);
        for _ in 0..60 * 7 {
            (w.player.x, w.player.y) = match how { 0 => (3.5, 11.), 1 => (AT.0, AT.1 + 4.6), _ => (AT.0, AT.1 + 1.9) };
            hold(&mut w);
            step(&mut w, Input { pitch: -0.2, ..Default::default() });
        }
        w.mobs[0].body.worn
    };
    let (left, lit, looked) = (worn(0), worn(1), worn(2));
    println!("left alone {left}, lit {lit}, looked at {looked}");
    assert!(left > lit + 100 && left > looked + 150, "{left} {lit} {looked}");
}

/// Cut something else open beside it and it is the better for it. The axe does not get as far as its plates from there.
#[test]
fn somebody_elses_blood_is_as_good() {
    let worn = |bleeds: bool| {
        let mut w = prism();
        w.lab_beast(MobKind::Bonehand, AT.0 + 1.2, AT.1);
        let k = w.mobs.iter().position(|m| m.kind == MobKind::Bonehand).unwrap();
        w.mobs[k].set(Mode::Sleep);
        wield(&mut w, Weapon::Axe);
        if bleeds { for _ in 0..7 { (w.player.x, w.player.y, w.player.ready_at) = (AT.0 + 2.6, AT.1, 0.); for i in 0..50 { w.player.ether = 99.9; hold(&mut w); step(&mut w, Input { attack: i == 0, aim: Some(std::f32::consts::PI), ..Default::default() }); } } }
        (w.player.x, w.player.y) = (3.5, 11.);
        pin(&mut w, 10.);
        w.mobs.iter().find(|m| m.kind == MobKind::Prism).unwrap().body.worn
    };
    let (cut, not) = (worn(true), worn(false));
    assert!(cut > not + 60, "{cut} {not}");
}

/// A suit is heavy: you can see it coming.
#[test]
fn a_whole_suit_makes_it_slow() {
    let (full, bare) = (suited(), stripped());
    let (f, b) = (&full.mobs[0], &bare.mobs[0]);
    assert!(f.legs() < b.legs() * 0.75 && f.tell() > b.tell() * 1.3 && b.tell() > 0.35, "{} {}, {} {}", f.legs(), b.legs(), f.tell(), b.tell());
}

// ------------------------------------------------------------ breaking
#[test]
fn an_edge_skates_off_a_whole_suit_and_weight_cracks_it() {
    let one = |a: Weapon, full: bool| { let mut w = if full { suited() } else { stripped() }; wield(&mut w, a); let hurt = blow(&mut w, (0., 1.2), 0.); (hurt, said(&w, tuning::changes::prism::RINGS)) };
    let (sword, bare) = (one(Weapon::Sword, true), one(Weapon::Sword, false));
    assert!(sword.1 == 1, "it rings: {sword:?}");
    assert!(bare.0 >= 2 && bare.1 == 0, "{bare:?}");
    // Here and there an edge finds a seam, and one place says little: in 2.1.11 the middle took no harm and 19 of these 117 did, now one does. An axe
    // is the same in both.
    let all_over = |a: Weapon| (0..9).flat_map(|p| (0..13).map(move |b| (0.1 - p as f32 * 0.07, (b as f32 - 6.) * 0.03))).map(|(pitch, beside)| struck(a, pitch, beside)).fold((0, 0), |n, s| (n.0 + (s.0 > 0) as u32, n.1 + s.1));
    let (sword, axe) = (all_over(Weapon::Sword), all_over(Weapon::Axe));
    println!("of 117 places: a sword does harm at {} and costs {} of the plates, an axe at {} and {}", sword.0, sword.1, axe.0, axe.1);
    assert!(sword.0 <= 3 && axe.0 == 117, "and that is all: {sword:?}, {axe:?}");
    assert!(axe.1 > sword.1 * 3, "{axe:?} against {sword:?}");
}

/// One blow at a whole suit, so many radians beside its middle: the harm, the plates' grains it cost, and the rest of it.
fn struck(a: Weapon, pitch: f32, beside: f32) -> (i32, u32, u32) {
    let mut w = suited();
    (w.mobs[0].face, w.mobs[0].hp, w.mobs[0].max_hp) = (-UP, 20, 20);
    wield(&mut w, a);
    let d = if a.info().balls > 0 { 3. } else { 1.2 };
    (w.player.x, w.player.y, w.player.ready_at, w.player.charges) = (AT.0, AT.1 + d, 0., 9);
    let had = (w.mobs[0].hp, w.mobs[0].body.worn, w.mobs[0].body.left - w.mobs[0].body.worn);
    for k in 0..40 { let m = &mut w.mobs[0]; (m.x, m.y) = AT; m.set(Mode::Stagger); m.timer = 9.; step(&mut w, Input { attack: k == 0, pitch, aim: Some(UP + beside), ..Default::default() }); }
    let m = &w.mobs[0];
    (had.0 - m.hp, had.1 - m.body.worn, had.2 - (m.body.left - m.body.worn))
}
/// Low on the breast there is a gap between the plates: an edge is stopped on both sides of it, and a point goes in. A little higher and
/// to the side there is none within its reach, and the plate turns it.
#[test]
fn a_point_finds_the_gap() {
    let (gap, plate, edge) = (struck(Weapon::Spear, -0.5, 0.), struck(Weapon::Spear, -0.35, -0.1), struck(Weapon::Sword, -0.5, 0.));
    assert!(gap.0 >= 2 && edge.0 == 0, "{gap:?} {edge:?}");
    assert!(plate.0 == 0 && plate.1 > 0, "it met the plate, and that is all: {plate:?}");
}
/// Plain steel does for it, sooner the less it wears. From all sides, for what covers it on one is not there on another: from behind
/// more plates can make a better mark. That was so in 2.1.11 as well: from 15 stances and 40 sides 124 of 600 times, and 132 now.
#[test]
fn plain_fighting_is_enough() {
    let (mut all, mut more) = ((0, 0, 0), 0);
    let (bare, met, full) = (stripped(), prism(), suited());
    for k in 0..40 {
        let of = |w: &World| blows_on(Weapon::Sword, w.clone(), k as f32 * std::f32::consts::TAU / 40.);
        let (bare, met, full) = (of(&bare), of(&met), of(&full));
        println!("a sword, side {k}: bare {bare}, as met {met}, in all its plates {full}");
        assert!(bare < met && (4..=9).contains(&met) && bare < full && full <= 14 && (met <= full || !(6..=22).contains(&k)), "side {k}: {bare} {met} {full}");
        all = (all.0 + bare, all.1 + met, all.2 + full);
        more += (met <= full) as u32;
    }
    println!("a sword, all sides: {all:?}, and no fewer with all its plates from {more}");
    assert!(all.0 * 2 < all.1 && all.1 * 11 < all.2 * 10 && more >= 28, "{all:?}, and no fewer with all its plates from {more} sides");
}
#[test]
#[ignore = "a measurement"]
fn where_it_is_struck() {
    for a in [Weapon::Sword, Weapon::Spear, Weapon::Axe, Weapon::Pistol] { for pitch in [0.2, 0., -0.2, -0.35, -0.5, -0.7, -0.9] { println!("{a:?} at {pitch}: {:?}", [-0.3, -0.2, -0.1, 0., 0.1, 0.2, 0.3].map(|b| struck(a, pitch, b))); } }
}

/// By how loud and how near, whatever it was: too far off, or not loud enough, and nothing comes of it.
#[test]
fn a_loud_noise_close_by_takes_a_plate_off() {
    let after = |r: f32, d: f32| {
        let mut w = suited();
        let had = all(&w);
        w.lab_noise(AT.0 + d, AT.1, r);
        step(&mut w, Input::default());
        let m = &w.mobs[0];
        let got = (m.plates(), m.mode == Mode::Stagger, said(&w, beings::OWN));
        pin(&mut w, 0.5);
        assert!((all(&w) - had).abs() < 0.05, "what it was worth is on the floor");
        got
    };
    assert_eq!(after(tuning::noise::BOMB, 3.), (4, true, 1));
    assert_eq!(after(26., 3.), (5, true, 1));
    assert_eq!(after(tuning::building::ROOF_HEARD, 2.), (5, true, 1));
    for (r, d) in [(26., 9.), (tuning::noise::SMASH, 1.), (tuning::noise::HIT, 0.), (tuning::changes::prism::RING_HEARD, 0.)] { assert_eq!(after(r, d), (6, false, 0), "{r} from {d}"); }
}

/// Not twice for the same racket.
#[test]
fn it_is_only_shaken_every_so_often() {
    let mut w = suited();
    for _ in 0..60 { w.lab_noise(AT.0 + 2., AT.1, 26.); hold(&mut w); step(&mut w, Input::default()); }
    assert_eq!(w.mobs[0].plates(), 5);
    for _ in 0..120 { w.lab_noise(AT.0 + 2., AT.1, 26.); hold(&mut w); step(&mut w, Input::default()); }
    assert_eq!(w.mobs[0].plates(), 4);
}

/// The gun itself, and not at it.
#[test]
fn a_shot_past_it_is_worth_a_plate() {
    let worn = |fires: bool| {
        let mut w = suited();
        wield(&mut w, Weapon::Pistol);
        (w.player.x, w.player.y, w.player.charges, w.player.ready_at) = (AT.0 + 3., AT.1, 5, 0.);
        for k in 0..30 { hold(&mut w); step(&mut w, Input { attack: fires && k == 0, aim: Some(-UP), ..Default::default() }); }
        w.mobs[0].plates()
    };
    assert_eq!((worn(true), worn(false)), (5, 6));
}

/// Loaded with ether, the same gun is the wrong tool.
#[test]
fn a_charge_feeds_it() {
    let shot = |charges: i32| {
        let mut w = prism();
        wield(&mut w, Weapon::Pistol);
        (w.player.charges, w.player.ether) = (charges, 60.);
        let had = all(&w);
        let worn = w.mobs[0].body.worn;
        let hurt = blow(&mut w, (0., 3.), 0.);
        (hurt, w.mobs[0].body.worn as i32 - worn as i32, all(&w) - had)
    };
    let (ether, powder) = (shot(0), shot(5));
    println!("ether {ether:?}, powder {powder:?}");
    assert!(ether.0 == 0 && ether.1 == 300 && ether.2.abs() < 0.1, "it is all in it: {ether:?}");
    assert!(powder.1 < 0, "{powder:?}");
}
/// Through the wet as well, and there is no more ether for it than went into the gun.
#[test]
fn what_comes_through_the_wet_feeds_it_too() {
    let mut w = prism();
    for _ in 0..4 { w.lab_pour(Stuff::Water, AT.0, AT.1); pin(&mut w, 0.5); }
    wield(&mut w, Weapon::Pistol);
    (w.player.charges, w.player.ether) = (0, 60.);
    let (hp, had) = (w.mobs[0].hp, all(&w));
    blow(&mut w, (0., 3.), 0.);
    assert!(w.mobs[0].hp >= hp && w.mobs[0].plates() > 2 && (all(&w) - had).abs() < 0.1, "{} {}", w.mobs[0].hp, all(&w) - had);
}

/// Gems do not come of blood, however often it is grown and broken.
#[test]
fn breaking_it_is_no_way_to_get_gems() {
    let mut w = prism();
    let had = w.player.craft.store.of(Stuff::Gem);
    let mut grew = 0;
    for _ in 0..4 {
        let worn = w.mobs[0].body.worn;
        spill(&mut w, 250, 1.2);
        (w.player.x, w.player.y) = (3.5, 11.);
        pin(&mut w, 6.);
        grew += w.mobs[0].body.worn.saturating_sub(worn);
        w.lab_noise(AT.0, AT.1, 34.);
        for _ in 0..180 { (w.player.x, w.player.y, w.player.ether) = (AT.0, AT.1 + 1.2, 0.); hold(&mut w); step(&mut w, Input::default()); }
    }
    let got = w.player.craft.store.of(Stuff::Gem) - had;
    println!("grew {grew}, got {got}");
    // The two it came with are its own.
    assert!(grew > 400 && got <= 481, "{grew} {got}");
}

// ------------------------------------------------------------ and otherwise
#[test]
fn it_comes_and_it_strikes_and_that_can_be_seen_coming() {
    let mut w = prism();
    (w.player.x, w.player.y) = (AT.0, AT.1 + 4.);
    w.mobs[0].set(Mode::Chase);
    let (mut drawn, mut most, mut hurt) = (0, 0, false);
    for _ in 0..60 * 8 {
        step(&mut w, Input::default());
        drawn = if w.mobs[0].mode == Mode::Windup { drawn + 1 } else { 0 };
        most = most.max(drawn);
        hurt |= w.events.iter().any(|e| e.kind == Ev::Hurt);
    }
    assert!(hurt && most > 21, "{hurt} {most}");
}

#[test]
fn it_goes_the_same_way_twice() {
    // It may fall on the way, and one of whom nothing is left is taken off the floor. So it is asked all along, and not only at the end.
    let run = || {
        let (mut w, mut told) = (prism(), vec![]);
        spill(&mut w, 300, 1.6);
        (w.player.x, w.player.y) = (AT.0, AT.1 + 3.);
        for k in 0..900 {
            step(&mut w, Input { attack: k % 50 == 0, ..Default::default() });
            if k % 10 == 0 { told.push((w.mobs.iter().map(|m| (m.x.to_bits(), m.y.to_bits(), m.body.worn, m.hp)).collect::<Vec<_>>(), w.grains.len())); }
        }
        told
    };
    let first = run();
    assert!(!first[0].0.is_empty());
    assert_eq!(first, run());
}

