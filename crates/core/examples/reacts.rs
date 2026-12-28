//! The laws of `gem_matter`'s example `elements`, given to the real rules as rows of their table, and nothing else changed. Each pair that
//! runs, burns or lies about is put together in the lab twice, with the table as it is written and with the laws' row in it, and what lies there
//! after five seconds, and how long anything burnt, is told side by side.
#[allow(dead_code)]
#[path = "../../matter/examples/elements.rs"]
mod laws;
use gem_core::World;
use gem_matter::{Stuff, bank::{MEETINGS, meet, name}, trial::{self, Rows}};

fn lies(rows: Option<Rows>, a: Stuff, b: Stuff) -> String {
    let (x, y) = (12., 7.);
    let mut w = World::lab(7);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    w.lab_relaid();
    w.watch(None);
    w.lab_rows(rows);
    for _ in 0..5 { w.step(&Default::default()); }
    // What is under goes first, and a fire last, onto what is to burn or to put it out.
    let mut two = [b, a];
    two.sort_by_key(|s| *s == Stuff::Ember);
    let mut burnt = 0;
    let mut wait = |w: &mut World, n: usize| for _ in 0..n { w.step(&Default::default()); burnt += !w.fires.is_empty() as usize; };
    for s in two {
        w.lab_do(|w| if s == Stuff::Ember { w.lab_light(x, y) } else { w.lab_pour(s, x, y) });
        wait(&mut w, 30);
    }
    wait(&mut w, 270);
    let mut of: Vec<(Stuff, f32)> = vec![];
    let mut add = |s: Stuff, much: f32| match of.iter_mut().find(|o| o.0 == s) { Some(o) => o.1 += much, None => of.push((s, much)) };
    for c in &w.pools.cells { add(c.stuff, c.deep); if let Some((s, d)) = c.under { add(s, d); } }
    of.retain(|o| o.1 > 0.05);
    of.sort_by_key(|o| o.0 as usize);
    let what = of.iter().map(|(s, d)| format!("{} {d:.1}", name(*s))).collect::<Vec<_>>().join(", ");
    format!("{}; {} loose, burnt {:.1} s", if what.is_empty() { "nothing runs" } else { &what }, w.grains.len(), burnt as f32 / 60.)
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("compare") { println!("rows\tsame\tnew\n{}\t{}\t{}", MEETINGS.len(), laws::agree(), laws::new().len()); return; }
    let new = laws::new();
    let (mut changed, mut staged) = (0, 0);
    println!("first\tsecond\tby law\tas it is\twith the law\tnot the same");
    for (a, b, how) in new {
        assert!(meet(a, b).is_none());
        let runs = |s: Stuff| s == Stuff::Ember || s.row().flow.is_some() || s.row().grows.is_some();
        if !runs(a) || !runs(b) { println!("{a:?}\t{b:?}\t{how:?}\t-\t-\tneeds a blade, a body or a loose grain"); continue; }
        let Some(rows) = trial::meeting(None, a, b, Some(how)) else { println!("{a:?}\t{b:?}\t{how:?}\t{}\t-\tthe rules take no such row", lies(None, a, b)); continue };
        let (was, is) = (lies(None, a, b), lies(Some(rows), a, b));
        (staged, changed) = (staged + 1, changed + (was != is) as u32);
        println!("{a:?}\t{b:?}\t{how:?}\t{was}\t{is}\t{}", (was != is) as u8);
    }
    eprintln!("{staged} staged, {changed} do something they did not");
}
