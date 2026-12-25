//! The dungeon of the day, its board, and whoever would cheat at it.

use gem_core::bot::Bot;
use gem_core::tape::{Recorder, Start, Tape};
use gem_core::{Input, Phase};
use gem_dungeon::daily::*;
use gem_dungeon::game::{Ask, Game, Hands};
use gem_dungeon::platform::{Desk, Platform, alone::Town};
use gem_dungeon::store::Store;
use gem_ui::{Action, Device, Press, Proof};

/// A run of that day by the bot, to its end or for so many steps.
fn played(day: u32, most: u32) -> (Tape, Phase, i32) {
    let (seed, delver) = of(day);
    let start = Start::New { seed, delver };
    let mut w = start.world().unwrap();
    let mut r = Recorder::new(start, &w).unwrap();
    let mut b = Bot::new(true);
    for _ in 0..most {
        if w.phase == Phase::Crossroads { w.climb_out(); r.between(gem_core::tape::Between::ClimbOut, &w); }
        if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        let i = b.play(&w);
        w.step(&i);
        w.events.clear();
        r.step(&i, None, &w);
    }
    r.close(&w);
    (r.tape().clone(), w.phase, w.player.gems)
}
/// The first day from which the bot comes back with something.
fn won() -> (u32, String, i32) {
    (20_800..20_830).find_map(|d| { let (t, p, g) = played(d, 60 * 60 * 25); (p == Phase::Won && g > 0).then(|| (d, t.to_text(), g)) }).expect("a day the bot gets out of")
}

#[test]
fn every_day_has_a_dungeon_of_its_own_and_a_date() {
    assert_eq!([0, 59, 11_016, 20_811, 20_881].map(date), [(1970, 1, 1), (1970, 3, 1), (2000, 2, 29), (2026, 12, 24), (2027, 3, 4)]);
    assert_eq!((day(86_399), day(86_400), board(20_811, "2.0.0")), (0, 1, "DAY_20261224_2.0.0".into()));
    let mut seeds: Vec<u32> = (0..400).map(|d| of(20_000 + d).0).collect();
    seeds.sort();
    seeds.dedup();
    assert!(seeds.len() > 398, "{}", seeds.len());
    assert!(gem_core::Delver::ALL.iter().all(|d| (0..60).any(|n| of(20_000 + n).1 == *d)));
}

/// The referee is this program, begun a second time.
fn ask(day: u32, gems: i32, tape: &str) -> Verdict {
    let mut r = Referee::new(env!("CARGO_BIN_EXE_gem_dungeon").into());
    r.ask(1, day, gems, tape.into());
    for _ in 0..6000 { if let Some((1, v)) = r.turn() { return v; } std::thread::sleep(std::time::Duration::from_millis(20)); }
    panic!("no verdict");
}
#[test]
fn a_true_run_is_right_and_an_invented_one_is_not() {
    let (day, tape, gems) = won();
    println!("day {day}: {gems} gems, {} letters, {} steps", tape.len(), Tape::from_text(&tape).unwrap().steps());
    let from = std::time::Instant::now();
    assert_eq!(ask(day, gems, &tape), Verdict::Right);
    println!("played again in {:.1} s", from.elapsed().as_secs_f32());
    assert_eq!(judge(day, gems + 1, &tape), Verdict::Wrong("another haul"));
    assert_eq!(judge(day + 1, gems, &tape), Verdict::Wrong("another dungeon"));
    assert_eq!(judge(day, gems, &tape[..tape.len() / 2]), Verdict::Wrong("no tape"));
    // Cut short but well made: he never got out.
    let (short, ..) = played(day, 600);
    assert_eq!(judge(day, gems, &short.to_text()), Verdict::Wrong("nobody got out"));
    // Another wins by walking where nobody can.
    let mut t = short.clone();
    for e in &mut t.entries { if let gem_core::tape::Entry::Steps { given, .. } = e { *given = (&Input { mx: f32::NAN, ..Input::default() }).into(); } }
    assert_eq!(judge(day, gems, &t.to_text()), Verdict::Wrong("no hand does that"));
    // With other hands on it than the ones that made its marks.
    let mut t = Tape::from_text(&tape).unwrap();
    let k = t.entries.iter().position(|e| matches!(e, gem_core::tape::Entry::Steps { n, .. } if *n > 2)).unwrap();
    if let gem_core::tape::Entry::Steps { given, .. } = &mut t.entries[k] { *given = (&Input { mx: -1., attack: true, ..Input::default() }).into(); }
    assert!(judge(day, gems, &t.to_text()) != Verdict::Right);
}

/// Whoever judges may fall over; the game does not even notice.
#[test]
fn a_referee_that_falls_over_takes_nothing_with_it() {
    let mut r = Referee::new("/bin/false".into());
    r.ask(4, 1, 1, "x".repeat(1 << 20));
    let v = (0..500).find_map(|_| { std::thread::sleep(std::time::Duration::from_millis(5)); r.turn() });
    assert_eq!(v, Some((4, Verdict::Wrong("it breaks the rules"))));
    let mut r = Referee::new("/no/such/program".into());
    r.ask(5, 1, 1, String::new());
    assert_eq!(r.turn(), Some((5, Verdict::Unsure)));
    assert_eq!(ask(1, 1, "tape1\nrubbish"), Verdict::Wrong("it does not play"));
}

fn frame(g: &mut Game) { g.frame(1. / 60., &Hands { input: Input::default(), look: (0., 0.), press: Press::default(), device: Device::Keyboard, ui: (640., 360.), to_ui: &|_, _, _| (0., 0.), key_name: &|_| String::new() }); }
/// From the title to the board, with a liar on it: played by the game itself and not by the rules alone.
#[test]
fn the_board_shows_who_has_told_the_truth() {
    unsafe { std::env::set_var("GEM_DUNGEON_ASIDE", env!("CARGO_BIN_EXE_gem_dungeon")); }
    let town = Town::default();
    let (ann, mut bo) = (town.person("Ann"), town.person("Bo"));
    let at = std::env::temp_dir().join(format!("gem-dungeon-day-{}", std::process::id()));
    std::fs::create_dir_all(&at).unwrap();
    let mut g = Game::new(&gem_art::Atlas::load(), Store::Folder(at.clone()));
    let mut desk = Desk::new(Box::new(ann), "1");
    let (day, tape, gems) = won();
    g.records.counted = 9;
    g.today(day);
    assert_eq!(g.records.counted, 0, "nothing of this run is counted yet");
    assert!(g.played(day) && !g.played(day + 1));
    g.bot = Some(Bot::new(true));
    let mut sent = None;
    for _ in 0..60 * 60 * 40 {
        frame(&mut g);
        if g.world.as_ref().unwrap().phase == Phase::Crossroads { g.act(Action::ClimbOut); }
        if let Some(a) = g.asks.iter().find(|a| matches!(a, Ask::Score { .. })) { sent = Some(a.clone()); break; }
        if g.world.as_ref().unwrap().phase == Phase::Lost { break; }
    }
    // The bot at the game's own clock may fare otherwise than above; what is sent has to be true all the same.
    if let Some(Ask::Score { day: d, gems, tape }) = &sent { assert_eq!((*d, judge(day, *gems, tape)), (day, Verdict::Right)); }
    println!("the game's own run {}", if sent.is_some() { "got out" } else { "did not get out" });
    // A second try is not written.
    g.today(day);
    g.asks.clear();
    // Now today's board, with one who tells the truth and one who does not.
    let today = desk.today();
    let b = board(today, "1");
    bo.score(&b, 99, &tape);
    desk.place.score(&b, gems, "tape1\nrubbish");
    g.world = None;
    // The page of the run that is over goes away first.
    for _ in 0..3 { frame(&mut g); }
    g.ui.show_today();
    for _ in 0..3000 { frame(&mut g); desk.frame(1. / 60., &mut g); if !g.ui.today.rows.is_empty() && g.ui.today.rows.iter().all(|r| r.proof != Proof::Waiting) { break; } std::thread::sleep(std::time::Duration::from_millis(5)); }
    let rows: Vec<_> = g.ui.today.rows.iter().map(|r| (r.place, r.name.as_str(), r.gems, r.me, r.proof)).collect();
    assert_eq!(rows, [(1, "Bo", 99, false, Proof::Wrong), (2, "Ann", gems, true, Proof::Wrong)], "a tape of another day, and no tape at all");
    let _ = std::fs::remove_dir_all(&at);
}
