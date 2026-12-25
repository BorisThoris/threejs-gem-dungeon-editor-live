//! Two programs that know nothing of each other but an address on this machine, with one dungeon for both, a real clock, and a line
//! between them that delays, loses, doubles and muddles. This program starts itself twice.

mod common;
use common::*;
use gem_core::mate::Mate;
use gem_core::{Delver, Input};
use gem_link::session::Opens;
use gem_link::udp::Udp;
use gem_link::wire::Bad;
use gem_link::world::Together;
use gem_link::{Session, Told};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const WHO: &str = "GEM_LINK_PROCESS";
/// Seconds that both play, and that the guest goes on once the host has left.
const PLAY: f64 = 25.;
const AFTER: f64 = 4.;

/// One of the two, when it is started as that; as a test by itself it does nothing. What it finds out goes out line by line.
#[test]
fn one_of_two() {
    let Ok(who) = std::env::var(WHO) else { return };
    let host = who == "host";
    let line = Poor::new(Udp::at("127.0.0.1:0").unwrap(), Bad { delay: 40., uneven: 25., loses: 0.03, doubles: 0.03 }, host as u32);
    let mut out = std::io::stdout();
    let mut say = |t: String| { writeln!(out, "= {t}").unwrap(); out.flush().unwrap(); };
    let mut m = if host {
        say(format!("at {}", line.line.me().unwrap()));
        let mut s = Session::host(me(0));
        s.opens = Opens::Always;
        Machine::new(0, s, Some(Together::new(77, Delver::ALL[0])), line)
    } else { Machine::new(1, Session::guest(me(1), Udp::find(&who).unwrap()), None, line) };
    let (mut bot, began, mut plays, mut marked, mut left) = (Mate::new(true), Instant::now(), None, 0, false);
    while began.elapsed().as_secs_f64() < 90. {
        let t = began.elapsed().as_secs_f64();
        if m.due <= t * 1000. {
            let (seat, mut i) = (m.s.seat(), Input::default());
            if let Some(d) = &mut m.world && let Some(w) = d.lend(seat) { if w.stands(seat) { i = bot.play(&w); } d.back(w); }
            m.runs(t * 1000., &mut |_, _, _| i.clone());
        }
        if let Some((step, sum)) = m.s.mark().filter(|k| k.0 != marked) { marked = step; say(format!("mark {step} {sum}")); }
        for t in std::mem::take(&mut m.told) { say(match t { Told::Parted { from, to, parts, .. } => format!("parted {from} {to} {parts:?}"), t => format!("told {t:?}") }); }
        if plays.is_none() && m.s.plays() && !m.s.alone() && (0..2).all(|k| m.s.who(k).is_some_and(|w| w.2 == gem_link::packet::State::Plays)) { plays = Some((t, m.line.sent, m.s.at(), m.waited)); say("plays".into()); }
        if let Some((from, sent, at, waited)) = plays {
            if !left && t > from + PLAY {
                left = true;
                let (s, took) = (m.line.sent, t - from);
                say(format!("sent {:.0} bytes and {:.1} packets a second, {:.1} steps a second, delay {}, waited {} turns", (s.1 - sent.1) as f64 / took, (s.0 - sent.0) as f64 / took, (m.s.at() - at) as f64 / took, m.s.delay(), m.waited - waited));
                if host { m.s.leave(&mut m.line); }
            }
            // What was said last is still on its way.
            if t > from + PLAY + if host { 0.5 } else { AFTER } { break; }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    say(format!("end reigns={} at={}", m.s.reigns(), m.s.at()));
}

struct Other { child: Child, out: BufReader<std::process::ChildStdout> }
impl Other {
    fn start(who: &str) -> Other {
        let mut child = Command::new(std::env::current_exe().unwrap()).args(["--exact", "one_of_two", "--nocapture", "--test-threads=1"]).env(WHO, who).stdout(Stdio::piped()).spawn().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Other { child, out }
    }
    /// The next it has to say. The test harness writes its own beside it, sometimes on the same line.
    fn says(&mut self) -> Option<String> { let mut l = String::new(); loop { l.clear(); if self.out.read_line(&mut l).unwrap() == 0 { return None; } if let Some((_, t)) = l.split_once("= ") { return Some(t.trim().into()); } } }
    fn all(mut self) -> Vec<String> { let mut all = vec![]; while let Some(l) = self.says() { all.push(l); } assert!(self.child.wait().unwrap().success(), "{all:?}"); all }
}
fn marks(all: &[String]) -> BTreeMap<u32, u32> { all.iter().filter_map(|l| { let (a, b) = l.strip_prefix("mark ")?.split_once(' ')?; Some((a.parse().unwrap(), b.parse().unwrap())) }).collect() }

#[test]
fn two_programs_keep_their_worlds_the_same_over_a_bad_line() {
    let mut host = Other::start("host");
    let at = host.says().unwrap();
    let guest = Other::start(at.strip_prefix("at ").unwrap());
    // The host is done first, and all it says is far less than waits in a pipe until somebody reads it.
    let (guest, host) = (guest.all(), host.all());
    let rest = |all: &[String]| all.iter().filter(|l| !l.starts_with("mark ")).cloned().collect::<Vec<_>>();
    let (h, g) = (rest(&host), rest(&guest));
    println!("host {h:#?}\nguest {g:#?}");
    let (a, b) = (marks(&host), marks(&guest));
    let both: Vec<u32> = a.keys().filter(|k| b.contains_key(k)).copied().collect();
    println!("{} marks in both, from step {:?} to {:?}", both.len(), both.first(), both.last());
    assert!(both.len() >= 20, "they have been together for long enough to tell: {both:?}");
    for k in both { assert_eq!(a[&k], b[&k], "at step {k}"); }
    assert!(!h.iter().chain(&g).any(|l| l.starts_with("parted")));
    assert!(g.last().unwrap().starts_with("end reigns=true"), "whoever is left goes on alone: {g:?}");
}
