//! A room as its sheet says (`crate::plans`): a place is found for each step in turn. If what follows will not fit, it goes back
//! a step and tries the next place; if nothing does, the room is left as it was.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::plans::{Of, Plan, Step, Want};

/// How many places are tried for the first step and for each of those after it, and how many in all before the room is given up.
const FIRST: usize = 24;
const NEXT: usize = 5;
const TRIES: i32 = 160;

/// What is there so far: where each step's things are, and which they are if they are things.
#[derive(Clone, Default)]
struct So { at: Vec<Vec<(At, Option<usize>)>>, lies: Vec<Lie>, smith: Option<usize> }

impl Dresser<'_> {
    pub(super) fn planned(&mut self, r: usize, p: &Plan) -> Filled {
        let mut tries = TRIES;
        self.onward(r, p, So::default(), &mut tries).map(|s| (s.lies, s.smith))
    }
    fn onward(&mut self, r: usize, p: &Plan, so: So, tries: &mut i32) -> Option<So> {
        let k = so.at.len();
        crate::plans::got(k);
        let Some((_, _, step)) = p.steps.get(k) else { return Some(so) };
        let (wants, maybe) = match step {
            Step::Clad(near) => { let mut so = so; so.smith = so.at[*near].first().and_then(|a| self.nearest_bed(r, a.0)); so.at.push(vec![]); return self.onward(r, p, so, tries); }
            Step::Put { wants, maybe, .. } | Step::Lie { wants, maybe, .. } => (wants, *maybe),
        };
        if let Step::Put { kind, there: true, lit, .. } = step {
            let old = self.p.f.things.iter().filter(|t| t.room == r && t.kind == *kind).map(|t| (t.id, (t.x as i32, t.y as i32))).find(|t| self.suits(r, t.1, wants, &so).is_some());
            if let Some((i, at)) = old {
                let mut so = so.clone();
                so.at.push(vec![(at, Some(i))]);
                let done = self.attempt(|s| { if let Some(l) = lit { s.p.f.things[i].on = *l; } s.onward(r, p, so, tries) });
                if done.is_some() { return done; }
            }
        }
        let places = self.places(r, wants, &so);
        for i in 0..places.len().smaller(if k == 0 { FIRST } else { NEXT }) {
            *tries -= 1;
            if *tries < 0 { return None; }
            let done = self.attempt(|s| { let so = s.done(r, step, &places[i..], &so)?; s.onward(r, p, so, tries) });
            if done.is_some() { return done; }
        }
        if !maybe { return None; }
        let mut so = so;
        so.at.push(vec![]);
        self.onward(r, p, so, tries)
    }
    /// One step, at the first of these places and as many more of them as it needs.
    fn done(&mut self, r: usize, step: &Step, places: &[At], so: &So) -> Option<So> {
        let mut so = so.clone();
        let mut here: Vec<(At, Option<usize>)> = vec![];
        match step {
            Step::Put { kind, least, most, lit, n, wants, .. } => {
                let gap = wants.iter().find_map(|w| if let Want::Apart(d) = w { Some(*d) } else { None }).unwrap_or(0.);
                for &at in places {
                    if here.len() == *most { break; }
                    if here.iter().any(|h| apart(h.0, at) < gap) { continue; }
                    let Some(i) = self.stand(r, *kind, at) else { if here.is_empty() { return None; } continue };
                    if let Some(l) = lit { self.p.f.things[i].on = *l; }
                    if let Some(n) = n { self.p.f.things[i].n = *n; }
                    if let Some(d) = self.off_wall(at.0, at.1) { self.turn(i, d); }
                    here.push((at, Some(i)));
                }
                if here.len() < *least { return None; }
            }
            Step::Lie { stuff, much, from, .. } => {
                let at = *places.first()?;
                let of = match from { Some(f) => Some(so.at[*f].first()?.1?), None => None };
                so.lies.push(if stuff.row().grows.is_some() { self.grow(r, *stuff, *much, at)? } else { self.lie(r, *stuff, *much, at, of)? });
                here.push((at, None));
            }
            Step::Clad(_) => {}
        }
        so.at.push(here);
        Some(so)
    }
    /// Where it may be, best first.
    fn places(&mut self, r: usize, wants: &[Want], so: &So) -> Vec<At> {
        let mut all: Vec<(f32, At)> = vec![];
        for at in self.floor(r) { if self.door2(r, at.0, at.1) >= 6 && let Some(s) = self.suits(r, at, wants, so) { all.push((s + self.rng.unit(), at)); } }
        all.sort_by(|a, b| b.0.against(&a.0));
        all.into_iter().map(|a| a.1).collect()
    }
    /// How good a place is, or that it is none.
    fn suits(&self, r: usize, at: At, wants: &[Want], so: &So) -> Option<f32> {
        let far = |of: &Of| match of { Of::Sleeper => self.abed(r, at.0, at.1), Of::Door => (self.door2(r, at.0, at.1) as f32).sqrt(), Of::Step(k) => so.at[*k].iter().map(|s| apart(s.0, at)).fold(99., Alike::smaller) };
        // Which way a thing looks, and what is one step on from it.
        let by = |k: &usize, ok: &dyn Fn(At) -> bool| so.at[*k].iter().any(|s| { let (dx, dy) = s.1.map_or((0, 1), |i| { let a = self.p.f.things[i].face; (a.cosine().round() as i32, a.sine().round() as i32) }); let (x, y) = (at.0 - s.0.0, at.1 - s.0.1); ok((x * dx + y * dy, x * dy - y * dx)) });
        let mut score = 0.;
        for w in wants {
            let ok = match w {
                Want::Wall => self.walls_by(at.0, at.1) == 1, Want::Corner => self.walls_by(at.0, at.1) > 1, Want::Open => self.walls_by(at.0, at.1) == 0,
                Want::Near(of, d) => { score -= (far(of) - d).abs() * 3.; true }
                Want::Within(a, b, of) => (*a..=*b).contains(&far(of)),
                Want::Before(k) => by(k, &|p| p == (1, 0)),
                Want::Beside(k) => by(k, &|(on, by)| (0..=1).contains(&on) && (1..=2).contains(&by.abs())),
                Want::Under(k) => so.at[*k].iter().any(|s| s.0 == at),
                Want::Apart(_) => true,
            };
            if !ok { return None; }
        }
        Some(score)
    }
}
