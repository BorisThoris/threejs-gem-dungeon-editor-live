//! `docs/ZERO.md` is what is still painted, and this holds it to the code. A picture baked beforehand, a noise, dice or a clock that
//! only the picture knows is in there with whoever takes it out, or it is not in the game; and no row comes back or comes in new.
//!
//! `ZERO=write` before the command brings the numbers down to what the code asks. It never puts one up.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::read_to_string;
use std::path::{Path, PathBuf};

/// The rows there were on 25 December 2026, and all that was asked of dice, noise and clocks then. Rows may go from the ledger and never come.
/// 75 came with the weapons made by dice, on 25 December.
const ROWS: [std::ops::RangeInclusive<u32>; 14] = [2..=2, 4..=5, 11..=12, 14..=16, 18..=18, 20..=24, 26..=26, 39..=40, 42..=45, 49..=49, 52..=59, 61..=62, 64..=69, 75..=75];
const MOST: usize = 726;
/// Functions that ask for them and paint nothing by it, and why.
const HARMLESS: &str = "0";

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..") }
fn files(dir: &Path, end: &str, to: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
        if f.is_dir() { files(&f, end, to); } else if f.extension().is_some_and(|e| e == end) { to.push(f); }
    }
}
/// Without comments and without the tests at the end of a file.
fn bare(s: &str) -> String {
    let s = s.split("#[cfg(test)]\nmod ").next().unwrap();
    s.lines().map(|l| l.split("//").next().unwrap()).collect::<Vec<_>>().join("\n")
}
/// Names and numbers with all that hangs on them by points and colons, and every other sign by itself.
fn words(s: &str) -> Vec<&str> {
    let mut all = vec![];
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let of = |c: char| c.is_alphanumeric() || c == '_';
        let n = if of(c) { rest.find(|c| !of(c)).unwrap_or(rest.len()) } else { c.len_utf8() };
        if !c.is_whitespace() { all.push(&rest[..n]); }
        rest = &rest[n..];
    }
    all
}
/// A number that is only good for stirring bits.
fn stirs(w: &str) -> bool { w.strip_prefix("0x").is_some_and(|h| h.trim_end_matches('u').replace('_', "").len() >= 6) }
/// Whether the words before a place are those.
fn follows(all: &[&str], k: usize, what: &[&str]) -> bool { k >= what.len() && all[k - what.len()..k] == *what }

/// Every function of the shaders, by file, and its words.
fn shader_fns<'a>(all: &'a [(String, String)]) -> Vec<(String, String, Vec<&'a str>)> {
    let mut to = vec![];
    for (file, s) in all {
        let w = words(s);
        let mut k = 0;
        while k < w.len() {
            if w[k] != "fn" { k += 1; continue; }
            let from = k + w[k..].iter().position(|w| *w == "{").unwrap();
            let mut deep = 0;
            let end = from + w[from..].iter().position(|w| { deep += (*w == "{") as i32 - (*w == "}") as i32; deep == 0 }).unwrap();
            to.push((file.clone(), w[k + 1].into(), w[from..end].to_vec()));
            k = end;
        }
    }
    to
}
/// How often each function of the shaders asks for noise, dice or a clock, or for another function that does.
fn asked_of_shaders(all: &[(String, String)]) -> BTreeMap<String, usize> {
    let fns = shader_fns(all);
    let calls = |b: &[&str], of: &BTreeSet<String>| (1..b.len()).filter(|k| b[*k] == "(" && of.contains(b[k - 1])).count();
    let mut dice: BTreeSet<String> = ["hash", "noise"].map(String::from).into();
    loop {
        let more: Vec<String> = fns.iter().filter(|f| !dice.contains(&f.1) && calls(&f.2, &dice) > 0).map(|f| f.1.clone()).collect();
        if more.is_empty() { break; }
        dice.extend(more);
    }
    let own = |b: &[&str]| (0..b.len()).filter(|k| match b[*k] {
        "fract" => b.get(k + 1) == Some(&"("), "time" => true,
        "w" => follows(b, *k, &["g", ".", "eye", "."]) || follows(b, *k, &["g", ".", "horizon", "."]), "y" => follows(b, *k, &["g", ".", "air", "."]), "x" => follows(b, *k, &["now", "."]),
        w => stirs(w),
    }).count();
    let mut to = BTreeMap::new();
    for (file, name, b) in &fns { let n = own(b) + calls(b, &dice); if n > 0 { *to.entry(format!("{file} {name}")).or_default() += n; } }
    to
}
/// The same of a file of the renderer's own, all in one.
fn asked_of_rust(s: &str) -> usize {
    let w = words(s);
    (0..w.len()).filter(|&k| {
        let called = w.get(k + 1) == Some(&"(") && !follows(&w, k, &["fn"]);
        match w[k] { "hash" | "noise" | "dice" | "roll" | "die" | "whim" | "unit" | "fract" => called, "span" => called && follows(&w, k, &["self", "."]), "Rng" => true, "time" => !follows(&w, k, &["fn"]), n => stirs(n) }
    }).count()
}
/// Pictures of the baked sheet that some code names, and every picture that is built into the game: each with the file that uses it,
/// and once more for every further time it does.
fn pictures(all: &[(String, String)]) -> BTreeSet<String> {
    let mut to = BTreeSet::new();
    let mut used = |file: &str, what: &str| { let mut name = format!("{file} {what}"); while !to.insert(name.clone()) { name += ", again"; } };
    for (file, s) in all {
        let w = words(s);
        for k in 0..w.len() {
            if w[k] != "Sprite" || w.get(k + 1) != Some(&":") { continue; }
            assert!(!matches!(w[k + 3], "{" | "*"), "{file} takes the names of pictures out of `Sprite`, and then nobody sees which it uses");
            if w[k + 3] != "$" { used(file, &format!("Sprite::{}", w[k + 3])); }
        }
        assert!(!w.windows(2).any(|w| w == ["Sprite", "as"]), "{file} calls `Sprite` by another name");
        for (k, _) in s.match_indices("include_bytes!") {
            let name = s[k..].split('"').nth(1).unwrap_or("").rsplit('/').next().unwrap();
            if ["png", "jpg", "webp", "bin", "ktx2", "rgba"].contains(&name.rsplit('.').next().unwrap()) { used(file, name); }
        }
    }
    to
}
fn read(dir: &str, end: &str) -> Vec<(String, String)> {
    let (at, mut all) = (root().join(dir), vec![]);
    files(&at, end, &mut all);
    all.sort();
    all.iter().map(|f| (f.strip_prefix(&at).unwrap().to_string_lossy().replace('\\', "/"), bare(&read_to_string(f).unwrap()))).collect()
}

/// The lines of the table under a heading, cell by cell.
fn table<'a>(s: &'a str, under: &str) -> Vec<Vec<&'a str>> {
    let s = s.split_once(&format!("## {under}\n")).unwrap_or_else(|| panic!("docs/ZERO.md has no part called {under}")).1;
    s.split("\n## ").next().unwrap().lines().filter(|l| l.starts_with("| ")).skip(1).map(|l| l.trim_matches('|').split('|').map(str::trim).collect()).collect()
}
/// What is wrong with the ledger, given what the code asks.
fn faults(ledger: &str, asked: &BTreeMap<String, usize>, shown: &BTreeSet<String>) -> Vec<String> {
    let mut to = vec![];
    let rows: BTreeSet<&str> = table(ledger, "Rows").iter().map(|r| r[0]).collect();
    for r in &rows { if !r.parse().is_ok_and(|r: u32| ROWS.iter().any(|a| a.contains(&r))) { to.push(format!("row {r} is new or was done: the ledger only grows shorter")); } }
    for r in table(ledger, "Rows") { if r.len() != 3 || r.iter().any(|c| c.is_empty()) { to.push(format!("row {} has no team, or says nothing", r[0])); } }
    let known = |to: &mut Vec<String>, what: &str, of: &str| for r in of.split(',').map(str::trim) { if r != HARMLESS && !rows.contains(r) { to.push(format!("{what} belongs to row {r}, and there is none")); } };
    let calls: BTreeMap<&str, (usize, &str)> = table(ledger, "Dice, noise and clocks").iter().map(|r| (r[0], (r[1].parse().unwrap(), r[2]))).collect();
    for (what, n) in asked {
        match calls.get(what.as_str()) {
            None => to.push(format!("{what} asks {n} times for dice, noise or a clock and is not in the ledger")),
            Some((had, _)) if had < n => to.push(format!("{what} asks {n} times for dice, noise or a clock, and the ledger allows {had}")),
            Some((had, _)) if had > n => to.push(format!("{what} asks only {n} times now and not {had}: run this with ZERO=write")),
            _ => {}
        }
    }
    for (what, (_, of)) in &calls { if asked.contains_key(*what) { known(&mut to, what, of); } else { to.push(format!("{what} asks for nothing any more: run this with ZERO=write")); } }
    let sum: usize = calls.values().map(|c| c.0).sum();
    if sum > MOST { to.push(format!("the ledger allows {sum} of them, and there never were more than {MOST}")); }
    let listed: BTreeMap<&str, &str> = table(ledger, "Pictures").iter().map(|r| (r[0], r[1])).collect();
    for p in shown { if !listed.contains_key(p.as_str()) { to.push(format!("{p} is a baked picture, is used, and is not in the ledger")); } }
    for (p, of) in &listed { if shown.contains(*p) { known(&mut to, p, of); } else { to.push(format!("{p} is used no more: take its line out")); } }
    to
}
fn asked() -> BTreeMap<String, usize> {
    let mut all = asked_of_shaders(&read("crates/render/src/shaders", "wgsl"));
    for (file, s) in read("crates/render/src", "rs") { let n = asked_of_rust(&s); if n > 0 { all.insert(file, n); } }
    all
}
fn shown() -> BTreeSet<String> {
    let mut all = vec![];
    for c in std::fs::read_dir(root().join("crates")).unwrap().map(|c| c.unwrap().file_name().into_string().unwrap()) {
        for (f, s) in read(&format!("crates/{c}/src"), "rs") { if !(c == "art" && f.starts_with("bin/")) { all.push((format!("{c}/{f}"), s)); } }
    }
    pictures(&all)
}

#[test]
fn whatever_is_painted_is_in_the_ledger_and_nothing_comes_back() {
    let at = root().join("docs/ZERO.md");
    let (asked, shown) = (asked(), shown());
    let mut ledger = read_to_string(&at).unwrap();
    if std::env::var("ZERO").is_ok_and(|v| v == "write") {
        let (head, calls) = ledger.split_once("## Dice, noise and clocks\n").unwrap();
        let calls: Vec<String> = calls.lines().filter_map(|l| {
            let c: Vec<&str> = l.trim_matches('|').split('|').map(str::trim).collect();
            let (true, Some(had)) = (c.len() == 3, c.get(1).and_then(|n| n.parse::<usize>().ok())) else { return Some(l.into()) };
            asked.get(c[0]).map(|n| format!("| {} | {} | {} |", c[0], had.min(*n), c[2]))
        }).collect();
        ledger = format!("{head}## Dice, noise and clocks\n{}\n", calls.join("\n"));
        std::fs::write(&at, &ledger).unwrap();
    }
    let all = faults(&ledger, &asked, &shown);
    let sum: usize = asked.values().sum();
    println!("{} rows, {sum} calls in {} places, {} pictures", table(&ledger, "Rows").len(), asked.len(), shown.len());
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// The test of the test: whatever somebody might slip in is told of.
#[test]
fn what_is_slipped_in_is_found() {
    let shader = |s: &str| asked_of_shaders(&[("a.wgsl".into(), bare(s)), ("common.wgsl".into(), "fn hash(p: vec2f) -> f32 { return fract(p.x * 0.1031); } fn noise(p: vec2f) -> f32 { return hash(p); }".into())]);
    let count = |s: &str| shader(s).get("a.wgsl fs").copied().unwrap_or(0);
    assert_eq!(count("fn fs() { let c = light(p); }"), 0);
    assert_eq!(count("fn fs() { let c = hash (p) + noise(\n p); } // hash(p)"), 2);
    assert_eq!(count("fn speckle(p: vec2f) -> f32 { return noise(p); } fn fs() { let c = speckle(p); }"), 1, "behind another name");
    assert_eq!(count("fn a(p: vec2f) -> f32 { return b(p); } fn b(p: vec2f) -> f32 { return hash(p); } fn fs() { let c = a(p); }"), 1, "and behind two");
    assert_eq!(count("fn fs() { let c = fract(sin(dot(p, q)) * 43758.5); }"), 1, "dice of its own");
    assert_eq!(count("fn fs() { let c = (n ^ (n >> 15u)) * 0x2c1b3c6du; }"), 1);
    assert_eq!(count("fn fs() { let c = sin(g.eye.w * 3.0) + cos(g.horizon.w); }"), 2, "a clock");
    assert_eq!(asked_of_rust("fn hash(x: i32) {} let a = hash(3) + self.unit() + self.span(0., 1.) + (s.time * 2.).sin() + x.fract(); let b = rows.span(1);"), 5);
    assert_eq!(asked_of_rust(&bare("let a = 1;\n#[cfg(test)]\nmod tests { fn a() { hash(1); } }")), 0);

    let used = |s: &str| pictures(&[("a.rs".into(), bare(s))]).into_iter().collect::<Vec<_>>();
    assert_eq!(used("let r = atlas.rect(Sprite :: Stairs, 0, 0, 0); // Sprite::Flag"), ["a.rs Sprite::Stairs"]);
    assert_eq!(used("let r = [Sprite::Stairs, Sprite::Stairs];"), ["a.rs Sprite::Stairs", "a.rs Sprite::Stairs, again"], "one more of what is there already");
    assert_eq!(used("let all = gem_art::Sprite::ALL;"), ["a.rs Sprite::ALL"]);
    assert_eq!(used("static A: &[u8] = include_bytes!(\"../../../assets/moss.png\");"), ["a.rs moss.png"]);
    for s in ["use gem_art::Sprite::*;", "use gem_art::Sprite::{Stairs, Flag};", "use gem_art::Sprite as S;"] { assert!(std::panic::catch_unwind(|| used(s)).is_err(), "{s}"); }

    let ledger = |rows: &str, calls: &str, shown: &str| format!("## Rows\n| Row | Seen | Team |\n|---|---|---|\n{rows}\n## Pictures\n| P | R |\n|---|---|\n{shown}\n## Dice, noise and clocks\n| W | N | R |\n|---|---|---|\n{calls}\n");
    let told = |l: &str, n: usize| faults(l, &[("a.wgsl fs".to_string(), n)].into(), &["Sprite::Joist".to_string()].into()).len();
    let (row, call, picture) = ("| 39 | joist | cavein |", "| a.wgsl fs | 2 | 39 |", "| Sprite::Joist | 39 |");
    assert_eq!(told(&ledger(row, call, picture), 2), 0);
    assert_eq!(told(&ledger(row, call, picture), 3), 1, "one more than it allows");
    assert_eq!(told(&ledger(row, call, picture), 1), 1, "one less, and nobody wrote it down");
    assert_eq!(told(&ledger(row, "", picture), 2), 1, "not in it at all");
    assert_eq!(told(&ledger(row, call, ""), 2), 1, "a picture that is not in it");
    assert_eq!(told(&ledger(&format!("{row}\n| 36 | writing | zero2 |"), call, picture), 2), 1, "a row that was done");
    assert_eq!(told(&ledger(&format!("{row}\n| 99 | dust | zero2 |"), call, picture), 2), 1, "a new row");
    assert_eq!(told(&ledger("| 40 | earth | soil18 |", call, picture), 2), 2, "a row taken out while something still belongs to it");
    assert_eq!(told(&ledger(row, &format!("| a.wgsl fs | {} | 39 |", MOST + 1), picture), MOST + 1), 1, "more than ever there was");
}
