//! A party of which one goes through a hole and the others do not: see `party/apart.rs`.

use gem_core::map::*;
use gem_core::party::PARTY_MAX;
use gem_core::places::PlaceId;
use gem_core::tape::sums;
use gem_core::*;

const REST: Input = Input { heavy: false, bench: 0, mx: 0., my: 0., sprint: false, aim: None, pitch: 0., attack: false, offhand: false, kick: false, use_: false, lamp: false, bar: false, drop_key: false, bag: false, mark: false, next: false, prev: false, slot: 0, toss: false, toss_force: 0, throw_arm: false, power: false, combat: false, offhand_draw: false, jump: false, low: false, use_held: false, loadout: 0 };
const UNDER: PlaceId = PlaceId(2);
const OVER: PlaceId = PlaceId(1);

/// So many of them in front of the thin ground of a real first floor, with no creature on it.
fn stands(seed: u32, n: usize) -> World {
    let mut w = World::lab_breaks(seed);
    w.mobs.clear();
    for k in 1..n { assert_eq!(w.joins(Delver::ALL[k]), Some(k)); }
    for k in 0..n { w.by(k, |w| (w.player.lives, w.player.max_lives) = (9, 9)); }
    w
}
fn steps(w: &mut World, all: &[Input], n: usize) { for _ in 0..n { w.step_party(all); w.events.clear(); } }
/// Which way `k` has to go for the thin ground, or for the hole there is.
fn way(w: &mut World, k: usize) -> Input {
    w.by(k, |w| {
        let p = (w.player.x, w.player.y);
        let hole = w.links().holes.iter().find(|h| h.over == w.floor.place).map(|h| { let l = w.links().lie(h.over).local_of([h.x as f32 + 0.5, h.y as f32 + 0.5, 0.]); (l[0], l[1]) });
        let near = |a: &&Thing| ((a.x - p.0).hypot(a.y - p.1) * 1000.) as i32;
        let Some(to) = hole.or_else(|| w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone).min_by_key(near).map(|t| (t.x, t.y))) else { return REST };
        let (x, y) = (to.0 - p.0, to.1 - p.1);
        let d = x.hypot(y);
        if d < 0.15 { REST } else { Input { mx: x / d * 0.3, my: y / d * 0.3, ..REST } }
    })
}
/// `k` walks into it while everybody else stands still.
fn falls(w: &mut World, k: usize) {
    let from = w.at(k);
    for _ in 0..60 * 40 {
        let mut all = [REST; PARTY_MAX];
        all[k] = way(w, k);
        steps(w, &all, 1);
        assert_eq!(w.phase, Phase::Play, "no card: {}", w.ended_by);
        if w.at(k) != from { return; }
    }
    panic!("seed {}: {k} did not fall", w.seed);
}

/// Whoever is left above has a way after the others: to the hole, or to the stair. And the stair below leaves without nobody.
#[test]
fn two_who_are_apart_can_always_meet_again() {
    for seed in [0, 100, 200, 300] { for k in [0, 1] {
        let mut w = stands(seed, 2);
        falls(&mut w, k);
        let o = 1 - k;
        assert_eq!((w.at(k), w.at(o)), (UNDER, OVER), "seed {seed}");
        assert_eq!(w.by(o, |w| w.way_after()), Ok(()), "seed {seed}");
        // Nobody goes on from below alone, whatever they have.
        let stair = |w: &World| w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < gem_core::ways::UP).map(|t| (t.x, t.y)).unwrap();
        w.by(k, |w| {
            for m in &mut w.mobs { m.gone = true; }
            w.player.gems = 99;
            let (x, y) = stair(w);
            let to = [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)].iter().map(|d| (x + d.0, y + d.1)).find(|p| w.floor.tile(p.0, p.1).open()).unwrap();
            let z = w.floor.ground_at(to.0, to.1);
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py, p.z, p.pz, p.vz, p.stood, p.face) = (to.0, to.1, to.0, to.1, z, z, 0., to, (y - to.1).atan2(x - to.0));
        });
        steps(&mut w, &[REST; 2], 2);
        let mut all = [REST; 2];
        all[k] = Input { use_: true, ..REST };
        steps(&mut w, &all, 1);
        assert_eq!((w.phase, w.at(k)), (Phase::Play, UNDER), "seed {seed}: the stair takes nobody without the other");
        assert!(w.by(k, |w| w.notice.contains("above")), "seed {seed}: {:?}", w.by(k, |w| w.notice.clone()));
        // The other steps into the hole, and there they are.
        falls(&mut w, o);
        steps(&mut w, &[REST; 2], 180);
        assert_eq!((w.at(0), w.at(1)), (UNDER, UNDER));
        assert!(w.stands(0) && w.stands(1), "seed {seed}: both live");
        for id in [UNDER, OVER] { assert_eq!(w.place_within(id, |w| w.audit()), Some(Ok(())), "seed {seed}"); }
    } }
}

/// Whoever comes after lands beside the one who waits right under the hole, and not in the same spot.
#[test]
fn whoever_follows_lands_beside_the_other() {
    let mut w = stands(0, 2);
    falls(&mut w, 0);
    steps(&mut w, &[REST; 2], 120);
    falls(&mut w, 1);
    steps(&mut w, &[REST; 2], 240);
    let (p, q) = (w.seat(0), w.seat(1));
    let d = (p.x - q.x).hypot(p.y - q.y);
    assert!(d > 0.6 && d < 6. && (p.z - q.z).abs() < 2.5, "{d} apart, {} and {} high", p.z, q.z);
}

/// By the stair as well, which asks nothing for what the one who fell owes already, and shows no card to the one who waits.
#[test]
fn the_stair_comes_out_where_the_other_is() {
    for seed in [0, 100] {
        let mut w = stands(seed, 3);
        falls(&mut w, 1);
        assert_eq!((w.toll, w.at(0)), (0, OVER), "the door up here has gone down as a debt");
        let gems = w.player.gems;
        for k in [0, 2] { w.by(k, |w| {
            for m in &mut w.mobs { m.gone = true; }
            let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < gem_core::ways::UP).map(|t| (t.x, t.y)).unwrap();
            let to = [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)].iter().map(|d| (t.0 + d.0, t.1 + d.1)).find(|p| w.floor.tile(p.0, p.1).open()).unwrap();
            let z = w.floor.ground_at(to.0, to.1);
            let p = &mut w.player;
            (p.x, p.y, p.px, p.py, p.z, p.pz, p.vz, p.stood, p.face) = (to.0, to.1, to.0, to.1, z, z, 0., to, (t.1 - to.1).atan2(t.0 - to.0));
        }); }
        steps(&mut w, &[REST; 3], 2);
        steps(&mut w, &[Input { use_: true, ..REST }, REST, REST], 1);
        assert_eq!([0, 1, 2].map(|k| w.at(k)), [UNDER; 3], "seed {seed}: {}", w.by(0, |w| w.notice.clone()));
        assert_eq!((w.phase, w.player.gems), (Phase::Play, gems));
        steps(&mut w, &[REST; 3], 60);
        assert_eq!(w.place_within(OVER, |w| w.audit()), Some(Ok(())));
        assert_eq!(w.audit(), Ok(()));
    }
}

#[test]
fn a_handoff_and_the_other_floor_survive_the_same_party_checkpoint() {
    use gem_core::share::Share;

    let mut w = stands(0, 3);
    falls(&mut w, 2);
    let (x, y) = (w.player.x.floor() + 0.5, w.player.y.floor() + 0.5);
    w.lab_stand(x - 0.2, y);
    w.by(1, |w| w.lab_stand(x + 0.2, y));
    w.player.items = vec![Item::Healing];
    w.player.gaps = 0;
    steps(&mut w, &[REST; 3], 1);
    // Start the handoff after reloading the split party, which rebinds each seat to its floor.
    let mut w = World::party_again(&w.party_whole()).expect("the split party loads");
    assert!(w.share(Share::Offer(1, 0, Item::Healing)));
    let offer = w.by(1, |w| w.share_waiting().expect("the other seat sees the offer"));

    let packed = w.party_whole();
    let mut back = World::party_again(&packed).expect("a handoff and a linked floor both load");
    assert!(back.party_whole() == packed, "the party changed on load");
    assert_eq!([0, 1, 2].map(|i| back.at(i)), [OVER, OVER, UNDER]);
    let healing = |w: &World| w.seat(1).items.iter().filter(|it| **it == Item::Healing).count();
    let before = healing(&back);
    assert!(back.by(1, |w| w.share(Share::Answer(offer.id, true))));
    assert_eq!(back.seat(0).at(0), None);
    assert_eq!(healing(&back), before + 1);
    assert_eq!(back.audit(), Ok(()));
}

/// On every machine the same, for whoever was there from the start and for whoever was handed it half way: with one of them on each floor.
#[test]
fn a_party_on_two_floors_is_the_same_on_every_machine() {
    for k in [0, 1] {
        let mut a = stands(0, 2);
        falls(&mut a, k);
        let text = a.party_whole();
        let mut b = World::party_again(&text).expect("it reads");
        assert_eq!(b.party_whole(), text);
        for n in 0..600 {
            let t = n as f32 * 0.02;
            let all = [Input { mx: t.cos() * 0.6, my: t.sin() * 0.6, aim: Some(t), attack: n % 90 < 20, ..REST }, Input { mx: -t.sin() * 0.6, my: t.cos() * 0.6, lamp: n == 100, ..REST }];
            // One machine looks through the one's eyes and the other through the other's.
            for (w, me) in [(&mut a, 0), (&mut b, 1)] { w.step_party(&all); w.hears(me); w.sit(me); w.events.clear(); w.sit(0); }
            if n % 60 == 0 { assert_eq!(sums(&a), sums(&b), "step {n}"); }
        }
        assert_eq!(a.party_whole(), b.party_whole());
    }
}

/// Each floor goes on with those who are on it: the clock goes once, blows and creatures of the one are nothing to the other, and what
/// is common stays common.
#[test]
fn what_happens_on_one_floor_does_not_happen_on_the_other() {
    let mut w = stands(0, 2);
    falls(&mut w, 1);
    let (time, gems) = (w.time, w.player.gems);
    steps(&mut w, &[REST; 2], 60);
    assert!((w.time - time - 1.).abs() < 0.01, "a second is a second: {}", w.time - time);
    assert_eq!(w.everybody().map(|p| p.0).collect::<Vec<_>>(), [0], "whoever is below is not here");
    w.by(1, |w| w.player.gems += 3);
    assert_eq!(w.player.gems, gems + 3);
    // Something hunts the one above, and the one below has nothing to do with it.
    let (x, y) = (w.player.x, w.player.y);
    w.lab_beast(MobKind::Bonehand, x + 1., y);
    if let Some(m) = w.mobs.last_mut() { m.mode = Mode::Chase; }
    let lives = [0, 1].map(|k| w.seat(k).lives);
    for _ in 0..60 * 20 { steps(&mut w, &[REST; 2], 1); if w.seat(0).lives < lives[0] { break; } }
    assert!(w.seat(0).lives < lives[0], "it strikes whoever is there");
    // Whoever dies up there lies there, and the run goes on below.
    w.by(0, |w| w.player.lives = 1);
    for _ in 0..60 * 30 { steps(&mut w, &[REST; 2], 1); if w.seat(0).lives == 0 { break; } }
    assert_eq!((w.seat(0).lives, w.phase, w.at(0)), (0, Phase::Play, OVER));
    steps(&mut w, &[REST; 2], 120);
    assert_eq!((w.phase, w.up(1)), (Phase::Play, true));
    w.by(1, |w| { w.player.lives = 0; });
}

/// The keys of a floor stay on it, with whoever is there.
#[test]
fn whoever_falls_leaves_the_keys_to_the_other() {
    let mut w = stands(0, 2);
    w.by(1, |w| w.player.keys = 2);
    let kits = w.seat(0).kits + w.seat(1).kits;
    falls(&mut w, 1);
    assert_eq!((w.seat(0).keys, w.seat(1).keys, w.seat(0).kits), (2, 0, kits));
    falls(&mut w, 0);
    assert_eq!((w.seat(0).keys, w.seat(1).keys), (0, 0), "nobody needs them below");
}

/// Whoever goes home from the other floor takes nothing along that anybody needs, and nobody waits for them.
#[test]
fn whoever_quits_on_the_other_floor_is_waited_for_by_nobody() {
    for k in [0, 1] {
        let mut w = stands(0, 2);
        falls(&mut w, k);
        w.quits(1 - k);
        steps(&mut w, &[REST; 2], 60);
        assert_eq!((w.phase, w.elsewhere().count()), (Phase::Play, 0));
        assert!(w.stands(k));
        assert_eq!(w.joins(Delver::ALL[2]), Some(1 - k), "and somebody else may have the seat");
        steps(&mut w, &[REST; 2], 30);
        assert!(w.stands(0) && w.stands(1));
    }
}
