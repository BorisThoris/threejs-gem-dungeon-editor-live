//! What the rules promise, on ten moments of play in `moments.txt`: what happens, and who could have noticed. Nobody is told
//! there what to say.

use gem_core::life::senses::Sense;
use gem_talk::facts::*;
use gem_talk::rules::*;
use gem_talk::talk::*;
use gem_talk::{Line, pieces};
use std::collections::{BTreeMap, HashSet};

fn sense(s: &str) -> Sense { match s { "Sight" => Sense::Sight, "Ear" => Sense::Ear, "Touch" => Sense::Touch, "Nose" => Sense::Nose, "Told" => Sense::Told, _ => panic!("{s}") } }
fn who(s: &str) -> Who { *Who::ALL.iter().find(|w| w.name() == s).unwrap() }
fn val(s: &'static str) -> Val { match s { "yes" => Val::Yes, "no" => Val::No, _ => s.parse().map_or(Val::W(s), Val::N) } }

/// All ten, by one player in four runs. `change` puts another value in place of what a fact would be.
fn moments(seed: u32, change: Option<(&str, &'static str, &'static str)>) -> Vec<Line> {
    let (mut out, mut talk): (Vec<Line>, Option<(u32, Talk)>) = (vec![], None);
    let end = |t: &mut Talk, out: &mut Vec<Line>| { t.upto(1e6); out.append(&mut t.done); };
    for row in include_str!("moments.txt").lines() {
        let c: Vec<&'static str> = row.split('\t').collect();
        if c[0] == "scene" {
            let run = c[1].parse().unwrap();
            let mut said = Said::default();
            if let Some((r, mut t)) = talk.take() { end(&mut t, &mut out); if r == run { talk = Some((r, t)); } else { said = t.said; } }
            let t = &mut talk.get_or_insert_with(|| (run, Talk::new(seed, run, said))).1;
            (t.room, t.folk) = (c[2].parse().unwrap(), c[3].split(' ').map(|n| Speaker::new(who(n))).collect());
            continue;
        }
        let (t, at) = (&mut talk.as_mut().unwrap().1, c[0].parse::<f64>().unwrap());
        t.upto(at);
        for f in c[3].split(';').filter(|f| !f.is_empty()) {
            let (f, mut v) = f.split_once('=').unwrap();
            if let Some((g, from, to)) = change && g == f && from == v { v = to; }
            for by in c[2].split(' ').filter(|b| !b.is_empty()) { let (n, s) = by.split_once(':').unwrap(); if let Some(s1) = t.who(who(n)) { s1.learns(Fact::of(f).unwrap(), val(v), at, sense(s)); } }
        }
        if !c[4].is_empty() { t.struck(at, who(c[4])); }
        if !c[1].is_empty() { t.cue(at, c[1]); }
    }
    end(&mut talk.as_mut().unwrap().1, &mut out);
    out
}
fn text(l: &[Line]) -> Vec<String> { l.iter().map(|l| format!("{:.3}\t{}\t{}\t{}\t{}\t{:?}", l.at, l.who.name(), l.text, l.id(), l.reading.name(), l.mood)).collect() }

#[test]
fn a_seed_is_a_conversation() {
    assert_eq!(text(&moments(7, None)), text(&moments(7, None)));
    let all: HashSet<Vec<String>> = (0..60).map(|s| text(&moments(s, None))).collect();
    assert!(all.len() > 57, "{}", all.len());
}

#[test]
fn one_thing_changed_changes_what_is_said() {
    let base: HashSet<String> = moments(7, None).into_iter().map(|l| l.text).collect();
    for c in [("here.wall", "stone", "wood"), ("you.step", "water", "slag"), ("you.wet", "water", "oil"), ("goods.cracked", "yes", "no"), ("me.shut", "ice", "iron"), ("here.groans", "beam", "arch"), ("you.edge", "stone", "iron"), ("you.iron", "40", "7")] {
        let new: HashSet<String> = moments(7, Some(c)).into_iter().map(|l| l.text).collect();
        assert!(new.difference(&base).count() > 0 && new.intersection(&base).count() * 2 > base.len(), "{c:?}");
    }
}

/// Two rows of forty letters, short enough to be cut off, all of it on the list for the recordings.
#[test]
fn every_line_fits_and_can_be_recorded() {
    let lists: BTreeMap<&str, HashSet<String>> = Who::ALL.into_iter().map(|w| (w.name(), pieces::pieces(w).into_iter().map(|p| p.text).collect())).collect();
    for seed in gem_asked::seeds(60) { for l in moments(seed, None) {
        assert!(l.text.chars().count() <= 60 && !l.text.contains(['{', '}', '#', '|']), "{}", l.text);
        assert!(l.haste < 2. || l.text.chars().count() <= 44, "too long to shout: {}", l.text);
        for p in &l.pieces { assert!(lists[l.who.name()].contains(p), "{p} is on no list"); }
    } }
    // Whether it comes up there or not.
    for w in Who::ALL { let mut ids = HashSet::new(); for p in pieces::pieces(w) { assert!(p.text.chars().count() <= 60 && !p.text.contains(['{', '#']) && !p.rules.is_empty() && ids.insert(p.id), "{}", p.text); } }
}

/// A row can be read, somebody can say it, whatever it asks somebody can answer, and nothing in it is asked in vain.
#[test]
fn the_rows_hold_together() {
    let mut names = HashSet::new();
    for r in RULES.iter() {
        assert!(names.insert(&r.id), "{} twice", r.id);
        let can: Vec<Who> = Who::ALL.into_iter().filter(|w| r.who.iter().all(|t| w.traits().contains(t))).collect();
        assert!(!can.is_empty(), "nobody says {}", r.id);
        assert!(!r.row.say.is_empty(), "{}", r.id);
        if r.asks.is_empty() { continue; }
        // Not everybody can: if it was the one who would have had the answer, there is none.
        let mut answered = false;
        for one in can {
            let others: Vec<&Rule> = RULES.iter().filter(|q| q.id != r.id && q.on.contains(&r.asks) && Who::ALL.iter().any(|w| *w != one && q.who.iter().all(|t| w.traits().contains(t)))).collect();
            answered |= !others.is_empty();
            for q in others { assert!(!q.row.pairs || q.row.say.len() == r.row.say.len(), "{} does not go with {}", q.id, r.id); }
        }
        assert!(answered, "nobody answers {}", r.id);
    }
    let numbers: HashSet<u32> = RULES.iter().flat_map(|r| (0..r.row.say.len()).map(|w| r.wording(w)).chain([gem_core::rng::hash(&r.id)])).collect();
    assert_eq!(numbers.len(), RULES.iter().map(|r| r.row.say.len() + 1).sum::<usize>(), "two of them go by one number in the records");
}

/// Two recordings are joined only where a speaker would draw breath. Joined inside a sentence, 15 of 72 were not understood; said
/// whole, all were (`voices.md`). So a slot inside a sentence is recorded once for each thing it can be.
#[test]
fn a_join_is_a_breath() {
    for w in Who::ALL { for p in pieces::pieces(w) { assert!(p.text.ends_with(['.', '?', '!']), "{} ends inside a sentence", p.text); } }
}

fn two(seed: u32) -> Talk { let mut t = Talk::new(seed, 1, Said::default()); t.folk = vec![Speaker::new(Who::Nine), Speaker::new(Who::Four)]; t }

#[test]
fn what_is_urgent_cuts_off_what_is_not() {
    let mut t = two(1);
    t.cue(0., "quiet");
    let first = t.now.clone().expect("something to say");
    t.who(Who::Four).unwrap().learns(Fact::YouAt, Val::W("you"), 0.6, Sense::Sight);
    t.cue(0.6, "saw");
    assert_eq!(t.now.as_ref().unwrap().id(), "there");
    assert!(t.done[0].cut && t.done[0].text.ends_with('\u{2014}') && first.text.starts_with(t.done[0].text.trim_end_matches('\u{2014}')));
    // And what has waited too long is not said any more.
    let hushes = t.hushes;
    t.who(Who::Four).unwrap().learns(Fact::YouLamp, Val::Yes, 0.7, Sense::Sight);
    t.now.as_mut().unwrap().end = 9.;
    t.cue(0.7, "dark");
    assert_eq!(t.hushes, hushes + 1);
}

/// Whoever has only drawn breath has said nothing, and two warnings in one moment are not a stammer.
#[test]
fn nobody_is_cut_off_after_a_letter() {
    let mut t = two(1);
    t.cue(0., "quiet");
    t.struck(0.3, t.now.as_ref().unwrap().who);
    assert!(t.now.is_none() && t.done.is_empty());
    for seed in gem_asked::seeds(60) { for l in moments(seed, None).iter().filter(|l| l.cut) { assert!(l.text.chars().count() >= 6, "{}", l.text); } }
}

#[test]
fn who_has_been_seen_is_not_asked_after() {
    for seed in gem_asked::seeds(40) {
        let mut t = two(seed);
        for s in &mut t.folk { s.learns(Fact::YouNoise, Val::Yes, 0., Sense::Ear); }
        t.cue(0.1, "heard");
        // Before the shortest of them is over; once it is asked, it is asked.
        t.cue(0.5, "saw");
        t.upto(20.);
        assert!(t.done.iter().all(|l| !l.id().starts_with("ours") && !l.id().starts_with("drag")), "{:?}", t.done.iter().map(|l| &l.text).collect::<Vec<_>>());
    }
}

#[test]
fn nobody_chats_while_the_warden_is_near() {
    for seed in gem_asked::seeds(20) {
        let mut t = two(seed);
        for s in &mut t.folk { s.learns(Fact::WardenNear, Val::Yes, 0., Sense::Ear); }
        t.cue(1., "quiet");
        assert!(t.now.is_none());
        // Nor goes on with it, if that is how the room goes about it.
        let mut t = two(seed);
        t.cue(1., "quiet");
        t.small = false;
        t.upto(60.);
        assert_eq!(t.done.len(), 1);
    }
}

#[test]
fn who_is_down_says_nothing_and_no_answer_is_an_answer() {
    let mut t = two(3);
    t.who(Who::Nine).unwrap().learns(Fact::MeDown, Val::Yes, 0., Sense::Touch);
    t.who(Who::Four).unwrap().learns(Fact::FriendFell, Val::W("Nine"), 0., Sense::Sight);
    t.cue(0., "fell");
    t.upto(60.);
    assert_eq!(t.done.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Nine?"]);
}

/// A thing said is used up: for ten minutes, and small talk for six runs, after which it comes back in other words. The records carry that over, in few letters.
#[test]
fn what_was_said_is_used_up() {
    let (mut said, mut had) = (Said::default(), HashSet::new());
    for run in 1..=4 {
        let mut t = Talk::new(7, run, said);
        t.folk = vec![Speaker::new(Who::Nine), Speaker::new(Who::Four)];
        for k in 0..6 { t.cue(k as f64 * 40., "quiet"); }
        t.upto(1e4);
        // By the fourth there is little left that they have not had, and they would sooner be quiet.
        assert!(run > 3 || t.done.len() > 12, "run {run}: {} lines", t.done.len());
        for l in &t.done { assert!(had.insert((l.who, l.text.clone())), "again in run {run}: {}", l.text); }
        assert_eq!(Said::read(&t.said.text()), t.said);
        said = t.said;
    }
    let mut t = Talk::new(7, 4 + TIRED, said);
    t.folk = vec![Speaker::new(Who::Nine), Speaker::new(Who::Four)];
    for k in 0..6 { t.cue(k as f64 * 40., "quiet"); }
    t.upto(1e4);
    let new = t.done.iter().filter(|l| !had.contains(&(l.who, l.text.clone()))).count();
    assert!(t.done.len() > 12 && new * 3 > t.done.len(), "{new} new of {}", t.done.len());
    let mut full = Said::default();
    for k in 0..2000u32 { full.0.insert(k.wrapping_mul(0x9e37_79b1), k); }
    let text = full.text();
    assert!(text.len() < 5000 && !text.contains([' ', '\n']) && Said::read(&text).0.len() == KEPT && Said::read(&text).0.values().all(|r| *r >= 2000 - KEPT as u32));
    assert_eq!(Said::read("x,1.2.3,,zz.1"), Said::default());
}
