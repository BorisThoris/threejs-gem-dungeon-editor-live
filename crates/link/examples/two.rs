//! Two bots in one dungeon, each in a process of its own, over this machine's network:
//! `two host PORT SEED STEPS FILE` and `two join PORT STEPS FILE [WAIT]` (seconds before it knocks). FILE gets the sum of the world at every
//! 600th step, so two files that have the same lines were the same world.

use gem_core::mate::Mate;
use gem_core::*;
use gem_link::session::{Me, Opens};
use gem_link::udp::{Udp, peer};
use gem_link::world::Together;
use gem_link::{Session, Told, dice, rules};
use std::io::Write;
use std::time::{Duration, Instant};

/// What the bot does with the world as its own seat has it.
fn plays(world: &mut Option<Together>, seat: usize, bot: &mut Mate) -> Input {
    let Some(t) = world else { return Input::default() };
    let Some(w) = t.lend(seat) else { return Input::default() };
    let i = if w.stands(seat) { bot.play(&w) } else { Input::default() };
    t.back(w);
    i
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|v| v.parse::<u32>().ok()).unwrap_or_else(|| panic!("two host PORT SEED STEPS FILE | two join PORT STEPS FILE [WAIT]"));
    let host = a.first().is_some_and(|w| w == "host");
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], n(1) as u16));
    let (steps, file) = if host { (n(3), &a[4]) } else { (n(2), &a[3]) };
    let me = |name: &str, delver| Me { name: name.into(), delver, key: dice(), rules: rules(), dice: dice() };
    let mut out = std::fs::File::create(file).unwrap();
    let mut world = None;
    let (mut line, mut s) = if host {
        world = Some(Together::taped(n(2), Delver::ALL[0]));
        let mut s = Session::host(me("One", Delver::ALL[0]));
        s.opens = Opens::Always;
        (Udp::at(&at.to_string()).unwrap(), s)
    } else {
        std::thread::sleep(Duration::from_secs(a.get(4).map_or(0, |w| w.parse().unwrap())));
        (Udp::at("127.0.0.1:0").unwrap(), Session::guest(me("Two", Delver::ALL[1]), peer(at)))
    };
    let (mut bot, began, mut due, mut said, mut deep, mut raised, mut worst) = (Mate::new(true), Instant::now(), 0., 0, 0, 0, Duration::ZERO);
    let (mut turns, mut long) = (0u32, 0u32);
    loop {
        let now = began.elapsed().as_secs_f64() * 1000.;
        if now < due { std::thread::sleep(Duration::from_micros(((due - now) * 1000.) as u64)); continue; }
        due += 1000. / 60. / s.pace() as f64;
        let seat = s.seat();
        let i = plays(&mut world, seat, &mut bot);
        let t0 = Instant::now();
        s.turn(now as u64, &mut line, &mut world, &i);
        worst = worst.max(t0.elapsed());
        long += (t0.elapsed().as_millis() > 16) as u32;
        turns += 1;
        // Every half a minute how the line stands: a turn that takes longer than a step is what makes the others wait.
        if turns % 1800 == 0 { println!("{:>7.1} s, step {}: an input counts {} steps late, {long} of 1800 turns took longer than a step", now / 1000., s.at(), s.delay()); long = 0; }
        for t in s.told() { println!("{:>7.1} s, step {}: {t:?}", now / 1000., s.at()); assert!(!matches!(t, Told::Parted { .. }), "they have parted"); }
        raised += s.events().iter().filter(|e| e.kind == Ev::Mend).count();
        let Some(t) = &mut world else { continue };
        for (at, sum) in t.marks.drain(..) { writeln!(out, "{at} {sum:016x}").unwrap(); said = at; }
        let w = t.world();
        if w.depth != deep { deep = w.depth; println!("{:>7.1} s, step {}: floor {deep}, {} here, lives {:?}, {} gems", now / 1000., s.at(), w.seats(), (0..w.seats()).map(|k| w.seat(k).lives).collect::<Vec<_>>(), w.player.gems); }
        if w.phase == Phase::Crossroads && host { s.does(tape::Between::ClimbOut); }
        let over = matches!(w.phase, Phase::Won | Phase::Lost);
        if over || s.at() >= steps {
            println!("{:>7.1} s, step {}: {:?} on floor {}, {:?}; last mark at step {said}, {raised} lives mended, the longest turn {:.1} ms, an input counts {} steps late", now / 1000., s.at(), w.phase, w.depth, w.ended_by, worst.as_secs_f64() * 1000., s.delay());
            // The other one may still need what is on its way.
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end { s.turn(began.elapsed().as_millis() as u64, &mut line, &mut world, &Input::default()); std::thread::sleep(Duration::from_millis(8)); if let Some(t) = &mut world { for (at, sum) in t.marks.drain(..) { writeln!(out, "{at} {sum:016x}").unwrap(); } } }
            s.leave(&mut line);
            // Only the host has seen all of it.
            if let Some(t) = world.as_ref().and_then(|t| t.tape.as_ref()) { std::fs::write(format!("{file}.tape"), t).unwrap(); }
            return;
        }
    }
}
