//! Bytes from anybody.

mod common;
use common::*;
use gem_core::rng::Rng;
use gem_core::tape::Between;
use gem_core::{Input, Item as Thing, Weapon, World};
use gem_link::bytes::{In, Out};
use gem_link::item::{self, Held, Item, Note};
use gem_link::packet::{Got, Packet, Piece, Run, Said, Sits, State, Turn, Why};
use gem_link::tuning::*;
use gem_link::wire::{Bad, Net};
use gem_link::{Peer, SEATS, Told};

fn choice(r: &mut Rng) -> Between {
    let n = |r: &mut Rng| [0, 3, 17, usize::MAX][r.int(0, 3) as usize];
    match r.int(0, 10) {
        0 => Between::UseItem(n(r)), 1 => Between::Swap(n(r), n(r)), 2 => Between::Equip(*r.pick(Weapon::ALL)), 3 => Between::Guess((0..r.int(0, 5)).map(|_| (*r.pick(Thing::ALL), *r.pick(Thing::ALL))).collect()),
        4 => Between::FaceCrown, 5 => Between::ClimbOut, 6 => Between::ContinueCycle, 7 => Between::Mend, 8 => Between::from_text("bind Iron").expect("iron"), 9 => Between::Stays, _ => Between::Snuff,
    }
}
fn things(r: &mut Rng, n: usize) -> Vec<Item> {
    let mut was = Item::default();
    (0..n).map(|_| {
        was.does.clear();
        if r.chance(0.4) { let slot = if r.chance(0.2) { r.next() as u8 } else { 0 }; was.held = Held::from(&Input { slot, toss: slot > 0 && r.chance(0.7), ..fidgets(r.int(0, 3) as u16, r.next() % 100_000, None) }); }
        if r.chance(0.05) { was.does = (0..r.int(1, DOES as i32)).map(|_| choice(r)).collect(); }
        if r.chance(0.1) { was.note = *r.pick(&[Note::Plays, Note::Still, Note::Goes, Note::Comes(gem_core::Delver::ALL[1])]); }
        was.clone()
    }).collect()
}
fn packets(r: &mut Rng) -> Vec<Packet> {
    let sits = |r: &mut Rng| Sits { peer: Peer { at: r.next() as u128, door: r.next() as u16 }, key: r.next() as u64, delver: gem_core::Delver::ALL[0], name: "Ünal ✦".into(), state: *r.pick(&[State::Coming, State::Plays, State::Away]), body: r.chance(0.5), ready: r.chance(0.5) };
    let cur = r.next() >> 4;
    let turn = Turn { no: r.next(), cur, acks: [cur, cur + 4, cur.wrapping_sub(9), 0], base: r.next() >> 3, lost: r.chance(0.5), near: r.chance(0.5), wants: r.chance(0.5).then(|| (gem_core::Delver::ALL[2], true)), since: r.next() >> 5, spare: -1, usual: 33, delay: 4, mark: r.chance(0.5).then(|| (cur - cur % 60, r.next())), got: r.chance(0.5).then(|| Got { id: 3, first: 9, after: r.next() }),
        runs: (0..r.int(0, 4) as usize).map(|k| Run { seat: k, from: cur + 1, items: things(r, 6) }).collect() };
    let len = r.int(1, 5000) as u32;
    let n = r.int(0, (len as i32 - 1) / PIECE as i32) as u16;
    let bytes = (0..PIECE.min(len as usize - n as usize * PIECE)).map(|_| r.next() as u8).collect();
    let party = |said| Packet::Party { secret: 5, seat: 1, reign: 0, said };
    vec![Packet::Knock { rules: 7, key: 1, cookie: 2, delver: gem_core::Delver::ALL[2], name: "Somebody".into() }, Packet::Cookie(9), Packet::No(Why::Full), Packet::Come { cookie: 1, secret: 2, seat: 3, reign: 4 },
        party(Said::Turn(turn)), party(Said::Roll([Some(sits(r)), None, Some(sits(r)), None], [1, 2, 3, 4])), party(Said::Piece(Piece { id: 4, step: 77, len, sum: 1, n, bytes })), party(Said::Bye(None)), party(Said::Bye(Some(Why::SentOff))),
        Packet::KnockAt { attempt: 9, rules: 7, key: 1, cookie: 2, delver: gem_core::Delver::ALL[2], name: "Somebody".into() },
        Packet::HeardAt { attempt: 9, reason: None }, Packet::HeardAt { attempt: 9, reason: Some(Why::Expired) }]
}

#[test]
fn what_is_written_is_read_and_fits_in_a_packet() {
    let mut r = Rng::new(1);
    for _ in 0..500 {
        for p in packets(&mut r) { let b = p.write(); assert!(b.len() <= MOST, "{} bytes", b.len()); assert_eq!(Packet::read(&b), Some(p)); }
        // A long run is cut where the room ends, and what there is of it is right.
        let all = { let n = r.int(1, 700) as usize; things(&mut r, n) };
        let mut o = Out::default();
        let room = r.int(1, 900) as usize;
        let n = item::write(all.iter(), room, &mut o);
        assert!(o.0.len() <= room + 3 && n <= RUN);
        assert_eq!(item::read(&mut In(&o.0)).as_deref(), Some(&all[..n]));
    }
}

/// Four seats that do everything at once still share one packet.
#[test]
fn the_fullest_turn_fits() {
    // As long as a real one gets, and longer than any that means something.
    let last = Thing::ALL[Thing::ALL.len() - 1];
    let b = Between::Swap(usize::MAX, usize::MAX);
    assert!(item::fits(&b) && item::fits(&Between::Guess(vec![(last, last); 3])) && !item::fits(&Between::Guess(vec![(last, last); 30])));
    let all: Vec<Item> = (0..600).map(|k| Item { held: Held::from(&fidgets(1, k * 7, None)), does: vec![b.clone(); DOES], note: Note::Plays }).collect();
    let t = Turn { cur: 1 << 30, mark: Some((3, 4)), got: Some(Got { id: u32::MAX, first: 1, after: 1 }), runs: (0..4).map(|seat| Run { seat, from: 1, items: all.clone() }).collect(), ..Turn::default() };
    let b = Packet::Party { secret: 1, seat: 0, reign: 0, said: Said::Turn(t) }.write();
    assert!(b.len() <= MOST, "{}", b.len());
    let Some(Packet::Party { said: Said::Turn(t), .. }) = Packet::read(&b) else { panic!("it reads back") };
    assert!(t.runs.len() == 4 && t.runs.iter().all(|r| !r.items.is_empty()), "at least a step of each gets through");
}

fn spoils(r: &mut Rng, mut b: Vec<u8>) -> Vec<u8> {
    match r.int(0, 4) {
        0 => for _ in 0..r.int(1, 4) { let k = r.int(0, b.len() as i32 - 1) as usize; b[k] ^= 1 << r.int(0, 7); },
        1 => b.truncate(r.int(0, b.len() as i32) as usize),
        2 => { let k = r.int(0, b.len() as i32 - 1) as usize; b[k] = *r.pick(&[0, 127, 128, 255]); }
        3 => { let k = r.int(0, b.len() as i32 - 1) as usize; let n = r.int(1, 40); for _ in 0..n { b.insert(k, r.next() as u8); } }
        _ => { let k = r.int(5, b.len().max(6) as i32) as usize; b.truncate(k); b.extend((0..r.int(0, 1300)).map(|_| r.next() as u8)); }
    }
    b
}

#[test]
fn rubbish_reads_as_nothing_or_as_something_possible() {
    let mut r = Rng::new(2);
    let mut whole = 0;
    assert!(Packet::read(&[]).is_none());
    for _ in 0..40_000 {
        let all = packets(&mut r);
        let b = r.pick(&all).write();
        let b = spoils(&mut r, b);
        let Some(p) = Packet::read(&b) else { continue };
        whole += 1;
        if let Packet::Party { said: Said::Turn(t), .. } = p { for i in t.runs.iter().flat_map(|r| &r.items) {
            let i = i.held.input();
            assert!([i.mx, i.my, i.pitch, i.aim.unwrap_or(0.)].iter().all(|v| v.is_finite()) && i.mx.abs() < 1.001 && i.my.abs() < 1.001, "{i:?}");
        } }
    }
    assert!(whole > 1000, "some of it still means something, or this proves little: {whole}");
}

#[test]
fn an_input_is_the_same_after_every_rounding_and_never_wild() {
    let mut r = Rng::new(3);
    let wild = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -0., 7., -400.];
    for n in 0..20_000 {
        let i = if n % 3 == 0 { Input { mx: *r.pick(&wild), my: *r.pick(&wild), pitch: *r.pick(&wild), aim: Some(*r.pick(&wild)), slot: r.next() as u8, ..fidgets(1, n, None) } } else { fidgets(2, n, None) };
        let i = Input { toss: n % 2 == 0, toss_force: (n >> 1) as u8, ..i };
        let h = Held::from(&i);
        let o = h.input();
        assert_eq!(Held::from(&o), h, "{i:?} then {o:?}");
        assert!([o.mx, o.my, o.pitch].iter().all(|v| v.is_finite()) && o.aim.is_none_or(|a| a.is_finite()));
        // The slot and throw force share a byte on the line.
        assert_eq!((o.slot, o.toss_force, o.toss), (i.slot & 63, i.toss_force & 3, i.toss));
        if n % 3 != 0 { assert!((o.mx - i.mx).abs() < 1e-4 && (o.aim.unwrap() - i.aim.unwrap()).abs() < 1e-4 && (o.attack, o.use_, o.slot, o.sprint) == (i.attack, i.use_, i.slot, i.sprint)); }
    }
}

/// Spoilt packets out of a party that is under way, from both its own addresses and strange ones, all the time.
#[test]
fn a_party_goes_on_while_rubbish_is_thrown_at_it() {
    let mut r = Rng::new(4);
    let mut rig = Rig::new(4, Bad { delay: 20., uneven: 10., loses: 0.02, doubles: 0.02 }, Toy::new(20_000), 2);
    let mut own: Vec<Vec<u8>> = vec![];
    for n in 0..3000 {
        rig.run(0.01, &mut fidgets);
        // What is really on the line, seen by somebody who sits beside it.
        if n % 3 == 0 { own.extend(rig.net.peek().into_iter().filter(|b| !b.is_empty()).take(3)); if own.len() > 200 { own.drain(..50); } }
        for _ in 0..6 {
            let b = if r.chance(0.5) && !own.is_empty() { r.pick(&own).clone() } else { let all = packets(&mut r); r.pick(&all).write() };
            let to = r.int(0, 2) as u16;
            // Those who are in the party are believed as long as they make sense, so from their addresses only what does not.
            let from = if r.chance(0.3) { r.int(0, 2) as u16 } else { r.int(20, 4000) as u16 };
            let b = if from > 2 && r.chance(0.3) { b } else { spoils(&mut r, b) };
            if from > 2 || Packet::read(&b).is_none() { rig.net.forge(from, to, b); }
        }
    }
    rig.run(1., &mut fidgets);
    for m in &rig.all { assert!(m.s.plays(), "{:?}", m.told); assert!(!m.told.iter().any(|t| matches!(t, Told::Parted { .. } | Told::Away(_))), "{:?}", m.told); }
}

/// One of the party itself lies: whatever comes of it, nobody falls over, and nothing grows.
#[test]
fn a_liar_in_the_party_breaks_nobodys_program() {
    for seed in 0..12 {
        let mut r = Rng::new(100 + seed);
        let mut rig = Rig::new(seed, Bad { delay: 10., uneven: 5., loses: 0., doubles: 0. }, Toy::new(5000), 2);
        rig.run(4., &mut fidgets);
        for _ in 0..3000 {
            rig.run(0.005, &mut fidgets);
            for b in rig.net.peek().into_iter().take(2) {
                let Some(Packet::Party { secret, seat, reign, .. }) = Packet::read(&b) else { continue };
                let all = packets(&mut r);
                let lie = match r.int(0, 2) { 0 => spoils(&mut r, b), _ => { let Packet::Party { said, .. } = r.pick(&all[4..]).clone() else { continue }; Packet::Party { secret, seat, reign: reign.wrapping_add(r.int(0, 2) as u8), said }.write() } };
                let from = rig.all.iter().find(|m| m.s.seat() == seat).map_or(0, |m| m.n);
                rig.net.forge(from, r.int(0, 2) as u16, lie);
            }
        }
        for m in &rig.all { let (steps, bytes) = m.s.keeps(); assert!(steps <= SEATS * 2 * KEPT && bytes <= 4 * SAVE_MOST, "{steps} steps, {bytes} bytes"); }
    }
}

/// Whatever can be on the line can be done to a real world, at any time.
#[test]
fn the_rules_stand_whatever_can_be_sent() {
    let mut r = Rng::new(5);
    for seed in 0..6 {
        let mut w = World::new(seed, gem_core::Delver::ALL[seed as usize % 3]);
        for i in things(&mut r, 3000) {
            for b in &i.does { b.on(&mut w); }
            w.step(&i.held.input());
            w.events.clear();
        }
        let p = &w.player;
        assert!([p.x, p.y, p.vx, p.vy, p.face].iter().all(|v| v.is_finite()));
    }
    let _ = Net::peer(0);
}
