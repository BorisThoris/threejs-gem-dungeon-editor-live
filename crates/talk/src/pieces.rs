//! Everything somebody can ever say, as a list of pieces to record. A piece is fixed text, and its name is made from who says
//! it and what: a line that is changed is one new recording, and all the others stay.

use crate::content::{FILL, Fill, STEPS};
use crate::facts::*;
use crate::rules::*;
use crate::talk::{JOIN, RATE};
use gem_core::rng::hash;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Whole, Opening, Ending }
pub struct Piece { pub id: String, pub text: String, pub readings: Vec<Reading>, pub places: Vec<Place>, pub rules: Vec<&'static str> }
impl Piece {
    /// Seconds it may take at the most.
    pub fn longest(&self) -> f64 { (0.35 + self.text.chars().count() as f64 / RATE) * 1.3 }
}
pub fn id(who: Who, text: &str) -> String { format!("{}_{:08x}", who.name().to_lowercase(), hash(text)) }

/// Every value a slot can have, as it is spoken.
fn values(f: Fact) -> Vec<String> {
    if let Some((_, steps)) = STEPS.iter().find(|s| s.0 == f) { return steps.iter().map(|s| s.1.into()).collect(); }
    match FILL.iter().find(|s| s.0 == f) { Some((_, Fill::Words(w))) => w.iter().map(|w| w.to_string()).collect(), Some((_, Fill::Numbers(a, b))) => (*a..=*b).map(number).collect(), None => panic!("{f:?} is spoken, and there is no list of what it can be") }
}
/// Every way a piece of a wording can come out.
fn ways(p: &str) -> Vec<String> {
    let all = |a: usize, b: usize, with: Vec<String>| with.iter().flat_map(|w| ways(&format!("{}{w}{}", &p[..a], &p[b..]))).collect();
    if let Some((a, b, table, _)) = hole(p) { return all(a, b, part(table).iter().flat_map(|r| r.1.iter().map(|w| w.to_string())).collect()); }
    if let Some((a, b, f)) = slot(p) { return all(a, b, values(f)); }
    vec![capital(p)]
}
pub fn pieces(who: Who) -> Vec<Piece> {
    let (mut all, mut at): (Vec<Piece>, HashMap<String, usize>) = Default::default();
    for r in RULES.iter().filter(|r| r.who.iter().all(|w| who.traits().contains(w))) { for say in r.row.say {
        let n = say.split('|').count();
        for (i, p) in say.split('|').enumerate() { for text in ways(p) {
            let k = *at.entry(text.clone()).or_insert_with(|| { all.push(Piece { id: id(who, &text), text, readings: vec![], places: vec![], rules: vec![] }); all.len() - 1 });
            let q = &mut all[k];
            for t in r.readings() { if !q.readings.contains(t) { q.readings.push(*t); } }
            let place = if n == 1 { Place::Whole } else if i == 0 { Place::Opening } else { Place::Ending };
            if !q.places.contains(&place) { q.places.push(place); }
            if !q.rules.contains(&r.id.as_str()) { q.rules.push(&r.id); }
        } }
    } }
    all
}
/// How long a line takes that is joined from these.
pub fn seconds<'a>(ps: impl ExactSizeIterator<Item = &'a str>) -> f64 { let gaps = ps.len().saturating_sub(1) as f64; 0.35 + JOIN * gaps + (ps.map(|p| p.chars().count()).sum::<usize>() as f64 + gaps) / RATE }
