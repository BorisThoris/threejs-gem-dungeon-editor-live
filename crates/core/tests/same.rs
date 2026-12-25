//! A run is the same on every machine: those who play together send each other only what they press.

use gem_core::play::Style;
use gem_core::tape::{Player, Recorder, Start, Tape};
use gem_core::*;

/// Somebody who plays with fire below, and somebody who walks about the land. What they do not get to, `scripts/same.mjs lab` does.
const KEPT: [(&str, fn() -> Tape); 2] = [("same.tape", below), ("same-land.tape", above)];

/// The tapes that `scripts/same.mjs check` plays in WebAssembly, and `same.exe` on Windows: each holds itself to the sums written on them,
/// so that three who agree with them agree with each other.
///
/// Whoever changes a rule changes what comes of it, and writes them afresh: `GEM_RENEW=1 cargo test -p gem_core --test same`.
#[test]
fn a_kept_tape_comes_out_as_it_is_written() {
    for (name, played) in KEPT {
        let at = format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"));
        if std::env::var_os("GEM_RENEW").is_some() { std::fs::write(&at, played().to_text()).expect("written"); }
        let t = Tape::from_text(&std::fs::read_to_string(&at).expect("the tape")).expect("a tape of this version");
        let (mut w, mut p) = Player::new(&t).expect("a run");
        while p.step(&mut w) { w.events.clear(); }
        assert!(p.tells(), "{name}: its marks were made by another count: GEM_RENEW=1");
        assert_eq!(p.parted(), None, "{name}: the rules come out otherwise than on the tape. If one was changed on purpose, GEM_RENEW=1 writes it afresh; if not, look for what is not the same every time.");
    }
}
fn taped(start: Start, steps: u32, mut plays: impl FnMut(u32, &World) -> Input) -> Tape {
    let mut w = start.world().unwrap();
    let mut r = Recorder::new(start, &w).unwrap();
    for n in 0..steps { let i = plays(n, &w); w.step(&i); w.events.clear(); r.step(&i, None, &w); if w.phase != Phase::Play { break; } }
    r.close(&w);
    r.tape().clone()
}
fn below() -> Tape {
    let mut bot = Style::Arsonist.player();
    taped(Start::New { seed: 4, delver: Delver::ALL[0] }, 60 * 60, |_, w| bot.play(w))
}
/// In long bends, so that no wall keeps them, with a blow at whatever is there now and then.
fn above() -> Tape {
    let t = taped(Start::Above { seed: 4, delver: Delver::ALL[0], open: 7 }, 60 * 60, |n, _| Input { my: 1., aim: Some(n as f32 * 0.004), sprint: n % 600 < 300, attack: n % 90 == 0, shove: n % 170 == 0, use_: n % 230 == 0, ..Default::default() });
    let (mut w, mut p) = Player::new(&t).unwrap();
    while p.step(&mut w) { w.events.clear(); assert!(w.floor.is_land(), "gone down after {} steps", p.at()); }
    t
}

/// One `sin` or one walk through a `HashMap` in the rules, and two who play together part, perhaps weeks later and in one place. The list of
/// what is meant is in the script; here it is only asked, because everybody runs these tests.
#[test]
fn no_rule_asks_the_machine() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/same.py");
    let said = ["python3", "python"].iter().find_map(|p| std::process::Command::new(p).args([script, "--check"]).output().ok()).expect("Python, which runs scripts/same.py");
    assert!(said.status.success(), "`python3 scripts/same.py` puts right what it can:\n{}{}", String::from_utf8_lossy(&said.stdout), String::from_utf8_lossy(&said.stderr));
}
