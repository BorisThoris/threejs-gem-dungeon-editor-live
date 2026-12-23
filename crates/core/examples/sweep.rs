//! Many runs by players of different tempers, and what came of them. Build it once, and then run the program itself:
//!
//! `cargo run -p gem_core --release --example sweep -- --runs 200 --styles plain,tinkerer --minutes 25 --threads 6 --out runs.tsv`
//!
//! `--without bind,set` takes pieces from every style and `--with torch` gives them: the same seeds with and without one are
//! what says how much it is worth. `--tell` says every five seconds what goes on. It prints a table; the file has a line for every run.

use gem_core::data::Delver;
use gem_core::play::{Piece, Style, check, tally};
use gem_core::state::Phase;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let num = |k: &str, d: f32| get(k).map_or(d, |v| v.parse().unwrap_or_else(|_| panic!("{k} wants a number")));
    let pieces = |k: &str| get(k).map_or(vec![], |v| v.split(',').map(|p| Piece::named(p).unwrap_or_else(|| panic!("no piece {p}"))).collect::<Vec<_>>());
    let styles: Vec<Style> = get("--styles").map_or(Style::ALL.to_vec(), |v| v.split(',').map(|p| Style::named(p).unwrap_or_else(|| panic!("no style {p}"))).collect());
    let (runs, first, minutes) = (num("--runs", 60.) as u32, num("--from", 0.) as u32, num("--minutes", 25.));
    let threads = (num("--threads", 6.) as usize).clamp(1, 6);
    let (without, with) = (pieces("--without"), pieces("--with"));
    let tell = a.iter().any(|x| x == "--tell");
    // The machine is shared.
    if let Ok(l) = std::fs::read_to_string("/proc/loadavg") { let l: f32 = l.split(' ').next().and_then(|l| l.parse().ok()).unwrap_or(0.); if l >= 40. && !a.iter().any(|x| x == "--anyway") { eprintln!("the load is {l}: not now"); std::process::exit(3); } }
    let jobs: Vec<(Style, u32)> = (first..first + runs).flat_map(|s| styles.iter().map(move |k| (*k, s))).collect();
    let (next, done) = (AtomicUsize::new(0), Mutex::new(vec![]));
    let bad = Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        let Some(&(style, seed)) = jobs.get(k) else { break };
        let d = Delver::ALL[seed as usize % Delver::ALL.len()];
        let mut n = 0u32;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tally::run(seed.wrapping_mul(7919).wrapping_add(5), d, tally::player(style, &without, &with), minutes, |w, b| { n += 1; if tell && n % 300 == 1 { println!("f{} {:.0} s at {:.1},{:.1} room {} lives {} gems {}/{} keys {} {:?} | {} | {} | {:?}", w.depth, w.time, w.player.x, w.player.y, w.player.room, w.player.lives, w.player.gems, w.toll, w.player.keys, w.player.items, b.goal_text(w), w.prompt.as_ref().map_or("", |p| &p.text), w.mobs.iter().filter(|m| !m.gone && (m.x - w.player.x).hypot(m.y - w.player.y) < 5.).map(|m| (m.kind, m.mode, m.hp)).collect::<Vec<_>>()); } if n % 40 == 0 { check::all(w) } else { check::step(w) } })));
        match r { Ok(Ok(t)) => done.lock().unwrap().push((k, style, seed, t)), Ok(Err(e)) => bad.lock().unwrap().push(format!("{style:?} {e}")), Err(_) => bad.lock().unwrap().push(format!("{style:?} seed {seed} panicked")) }
    }); });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    if let Some(p) = get("--out") {
        let mut o = std::io::BufWriter::new(std::fs::File::create(&p).expect("somewhere to write"));
        writeln!(o, "style\tseed\tdelver\tend\tby\tdepth\tgems\tether\tkills\tlost\tf1\tf2\tf3\tuses\tstuck").unwrap();
        for (_, s, n, t) in &done {
            let uses: Vec<String> = t.uses.iter().filter(|u| u.1.done > 0 || u.1.could > 0.).map(|(k, u)| format!("{k}:{}:{}", u.done, u.could)).collect();
            writeln!(o, "{s:?}\t{n}\t{:?}\t{:?}\t{}\t{}\t{}\t{:.0}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{}\t{}", t.delver, t.phase, t.ended_by, t.depth, t.gems, t.ether, t.kills, t.lost, t.floors[0], t.floors[1], t.floors[2], uses.join(","), t.stuck).unwrap();
        }
    }
    println!("{:<10}{:>5}{:>6}{:>7}{:>6}{:>6}{:>7}{:>7}{:>7}{:>8}", "style", "runs", "out", "floor2", "lost", "time", "gems", "kills", "hurt", "minutes");
    for &style in &styles {
        let v: Vec<&tally::Tally> = done.iter().filter(|d| d.1 == style).map(|d| &d.3).collect();
        let n = v.len().max(1) as f32;
        let of = |f: &dyn Fn(&tally::Tally) -> f32| v.iter().map(|t| f(t)).sum::<f32>();
        let is = |p: Phase| v.iter().filter(|t| t.phase == p).count();
        println!("{:<10}{:>5}{:>6}{:>7}{:>6}{:>6}{:>7.1}{:>7.1}{:>7.1}{:>8.1}", format!("{style:?}"), v.len(), is(Phase::Won), v.iter().filter(|t| t.depth > 1).count(), is(Phase::Lost), v.len() - is(Phase::Won) - is(Phase::Lost), of(&|t| t.gems as f32) / n, of(&|t| t.kills as f32) / n, of(&|t| t.lost as f32) / n, of(&|t| t.floors.iter().sum::<f32>()) / n / 60.);
        let mut by: BTreeMap<&str, u32> = BTreeMap::new();
        for t in v.iter().filter(|t| t.phase == Phase::Lost) { *by.entry(t.ended_by).or_default() += 1; }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|b| std::cmp::Reverse(b.1));
        println!("    killed by: {}", by.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
        let mut uses: BTreeMap<&str, (u32, u32, u32)> = BTreeMap::new();
        for t in &v { for (k, u) in &t.uses { let e = uses.entry(k).or_default(); e.0 += u.done; e.1 += (u.done > 0) as u32; e.2 += (u.could > 0.) as u32; } }
        println!("    done (times a run; runs that did, runs that could): {}", uses.iter().map(|(k, u)| format!("{k} {:.1} ({}/{})", u.0 as f32 / n, u.1, if u.2 > 0 { u.2.to_string() } else { "-".into() })).collect::<Vec<_>>().join(", "));
    }
    for &style in &styles {
        let mut h: BTreeMap<&str, u32> = BTreeMap::new();
        for d in done.iter().filter(|d| d.1 == style) { for (k, n) in &d.3.hurts { *h.entry(k).or_default() += n; } }
        println!("{style:?} hurt by: {}", h.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    }
    let bad = bad.into_inner().unwrap();
    for b in &bad { println!("BROKEN {b}"); }
    if !bad.is_empty() { std::process::exit(1); }
}
