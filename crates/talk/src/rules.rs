//! How a row of the content is written, and what it asks before it is said.

use crate::content::{PARTS, ROWS, STEPS, TOPICS};
use crate::facts::*;
use gem_core::rng::{Rng, hash};
use std::sync::LazyLock;

/// One thing that can be said, in one or more ways.
#[derive(Clone, Copy)]
pub struct Row {
    pub id: &'static str, /// What it answers, one or more: `saw`, `heard`, or what another row asks.
    pub on: &'static str, /// What somebody must be like to say it. Never a name.
    pub who: &'static str,
    /// What they must believe, all of it: `fact`, `!fact`, `fact=word`, `fact>=3`, `fact<=1`. The more it asks, the sooner it is said.
    pub when: &'static str,
    /// Ways to put it. `{fact}` is a value as it is spoken, `#table#` or `#table.fact#` a pick from `PARTS`, `|` a breath,
    /// where two recordings are joined.
    pub say: &'static [&'static str],
    /// What this asks of whoever else is there.
    pub asks: &'static str, /// 0 is small talk; from 1 it cannot wait, from 2 it is shouted, and it cuts off whatever is less.
    pub haste: f32, /// Once and never again, in any run.
    pub ever: bool, /// In how many runs of a hundred it is there to be said at all.
    pub odds: f32, /// Why the one who says it does not say what they believe.
    pub lie: &'static str, /// This one matters more than what it asks would tell.
    pub tells: f32,
    /// What everybody there knows once it is said.
    pub sets: Option<Fact>, /// Its ways answer the ways of the row before, one for one.
    pub pairs: bool,
}
/// Nothing out of the ordinary.
pub const ROW: Row = Row { id: "", on: "", who: "", when: "", say: &[], asks: "", haste: 0., ever: false, odds: 100., lie: "", tells: 0., sets: None, pairs: false };

/// A small exchange between the two dead: turn and turn about, and every way of a turn fits every way of the turn before.
pub struct Topic { pub id: &'static str, /// Whether the one who frets begins.
    pub frets: bool, pub when: &'static str, pub turns: &'static [&'static [&'static str]] }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Test { Is, Not, Word(&'static str), Least(i32), Most(i32) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Asks { pub fact: Fact, pub test: Test }
impl Asks {
    fn read(c: &'static str) -> Asks {
        let fact = |n: &str| Fact::of(n).unwrap_or_else(|| panic!("no such fact: {n}"));
        let num = |n: &str| n.parse().unwrap_or_else(|_| panic!("no number: {c}"));
        if let Some(n) = c.strip_prefix('!') { return Asks { fact: fact(n), test: Test::Not }; }
        if let Some((n, k)) = c.split_once(">=") { return Asks { fact: fact(n), test: Test::Least(num(k)) }; }
        if let Some((n, k)) = c.split_once("<=") { return Asks { fact: fact(n), test: Test::Most(num(k)) }; }
        if let Some((n, k)) = c.split_once('=') { return Asks { fact: fact(n), test: Test::Word(k) }; }
        Asks { fact: fact(c), test: Test::Is }
    }
    /// Nothing if it does not hold, and otherwise how much it tells: a named value more than a yes, and a yes more than a no.
    pub fn holds(&self, of: &Speaker) -> Option<f32> {
        let v = of.val(self.fact);
        match (self.test, v) {
            (Test::Not, v) => (!v.is_some_and(Val::holds)).then_some(0.5),
            (_, None) => None,
            (Test::Is, Some(v)) => v.holds().then_some(1.),
            (Test::Word(w), Some(v)) => match v { Val::W(k) => k == w, Val::N(n) => w.parse() == Ok(n), _ => false }.then_some(1.5),
            (Test::Least(k), Some(v)) => v.number().is_some_and(|n| n >= k).then_some(1.5),
            (Test::Most(k), Some(v)) => v.number().is_some_and(|n| n <= k).then_some(1.5),
        }
    }
}

/// A row, read.
pub struct Rule { pub id: String, pub on: Vec<String>, pub who: Vec<&'static str>, pub when: Vec<Asks>, pub asks: String, pub row: Row }
impl Rule {
    fn read(row: Row, id: String, on: &str, asks: String) -> Rule {
        Rule { id, on: on.split(' ').map(Into::into).collect(), who: row.who.split_whitespace().collect(), when: row.when.split_whitespace().map(Asks::read).collect(), asks, row }
    }
    /// A way of putting it by a name of its own, so that a new one moves no other.
    pub fn wording(&self, way: usize) -> u32 { hash(&format!("{}/{}", self.id, self.row.say[way])) }
    /// The readings its pieces are recorded in. What is shouted is never whispered, and the other way about.
    pub fn readings(&self) -> &'static [Reading] { if self.row.haste >= 2. { &[Reading::Raised] } else if self.row.haste >= 1. { &[Reading::Low, Reading::Raised] } else { &[Reading::Calm, Reading::Low] } }
    pub fn reading(&self, m: Mood) -> Reading {
        let want = if m == Mood::Hurt || self.row.haste >= 2. { Reading::Raised } else if m > Mood::Easy { Reading::Low } else { Reading::Calm };
        if self.readings().contains(&want) { want } else { *self.readings().last().unwrap() }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading { Calm, Low, Raised }
impl Reading { pub fn name(self) -> &'static str { match self { Reading::Calm => "calm", Reading::Low => "low", Reading::Raised => "raised" } } }

/// Every rule there is, in the order they stand in the content.
pub static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let mut all: Vec<Rule> = ROWS.iter().map(|r| Rule::read(*r, r.id.into(), r.on, r.asks.into())).collect();
    for t in TOPICS { for (i, say) in t.turns.iter().enumerate() {
        let name = |i: usize| format!("{}_{i}", t.id);
        let row = Row { id: t.id, who: if (i % 2 == 0) == t.frets { "dead literal" } else { "leads" }, when: if i == 0 { t.when } else { "" }, say, ..ROW };
        all.push(Rule::read(row, name(i), &if i == 0 { "quiet".into() } else { name(i) }, if i + 1 < t.turns.len() { name(i + 1) } else { String::new() }));
    } }
    all
});

// ------------------------------------------------------------ putting it into words
const NUMBERS: [&str; 20] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
pub fn number(n: i32) -> String {
    match n { ..0 => "no".into(), 0..20 => NUMBERS[n as usize].into(), 20..100 => { let (t, o) = (TENS[n as usize / 10 - 2], n as usize % 10); if o > 0 { format!("{t}-{}", NUMBERS[o]) } else { t.into() } } _ => "a great many".into() }
}
/// A value as it is spoken.
pub fn spoken(f: Fact, v: Val) -> String {
    match v {
        Val::N(n) => match STEPS.iter().find(|s| s.0 == f) { Some((_, steps)) => steps.iter().rev().find(|s| s.0 <= n).unwrap_or(&steps[0]).1.into(), None => number(n) },
        Val::W(w) => w.into(), Val::Yes => "yes".into(), Val::No => "no".into(),
    }
}
/// The table `name`: rows of what is picked by, and what there is to pick from. One row with nothing to pick by is all there is.
pub fn part(name: &str) -> &'static [(&'static str, &'static [&'static str])] { PARTS.iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("no such part: {name}")).1 }
/// The first `#table.fact#` in a text: where it stands, the table and the fact.
pub fn hole(w: &str) -> Option<(usize, usize, &str, Option<&str>)> {
    let a = w.find('#')?;
    let b = a + 1 + w[a + 1..].find('#')?;
    let (t, f) = match w[a + 1..b].split_once('.') { Some((t, f)) => (t, Some(f)), None => (&w[a + 1..b], None) };
    Some((a, b + 1, t, f))
}
/// The first `{fact}` in a text.
pub fn slot(w: &str) -> Option<(usize, usize, Fact)> { let a = w.find('{')?; let b = a + w[a..].find('}')?; Some((a, b + 1, Fact::of(&w[a + 1..b]).unwrap_or_else(|| panic!("no such fact in {w}")))) }
pub fn capital(p: &str) -> String { let mut c = p.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// One way of putting it, as the pieces it is joined from; nothing if a value it names is not known.
pub fn pieces(way: &str, of: &Speaker, dice: &mut Rng) -> Option<Vec<String>> {
    let mut w = way.to_string();
    let mut at = 0;
    while let Some((a, _, f)) = slot(&w[at..]) { of.belief(f)?; at += a + 1; }
    while let Some((a, b, table, by)) = hole(&w) {
        let rows = part(table);
        let key = by.map(|f| Fact::of(f).and_then(|f| of.val(f)).map_or(String::new(), |v| if let Val::W(w) = v { w.into() } else { String::new() }));
        let from = match key { Some(k) => rows.iter().find(|r| r.0 == k).or_else(|| rows.iter().find(|r| r.0 == "else"))?.1, None => rows[0].1 };
        w = format!("{}{}{}", &w[..a], dice.pick(from), &w[b..]);
    }
    while let Some((a, b, f)) = slot(&w) { w = format!("{}{}{}", &w[..a], spoken(f, of.val(f)?), &w[b..]); }
    Some(w.split('|').map(capital).collect())
}
