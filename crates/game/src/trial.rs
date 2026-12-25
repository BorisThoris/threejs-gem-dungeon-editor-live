//! `--autoplay SECONDS` with `--host` or with `--join ADDRESS`: two programs play with each other while nobody looks, and each says what it
//! has come to, so that both can be held side by side: the sums of the whole dungeon, and how long its pictures took.

use crate::game::Game;
use gem_core::Phase;
use gem_ui::{Action, Is};

/// Seconds the crossroads, or the end of a run, are looked at before the one who leads chooses: out into the light, and another run.
const LOOKS: f32 = 3.;

pub struct Trial { seed: u32, runs: u32, over: f32, told: u32, /// Milliseconds from one picture to the next, and of work in each, since they are in a dungeon.
    gaps: Vec<f32>, works: Vec<f32> }
impl Trial {
    pub fn asked(args: &[String]) -> bool { args.iter().any(|a| a == "--host" || a == "--join") }
    pub fn new(seed: u32) -> Trial { Trial { seed, runs: 0, over: 0., told: 0, gaps: vec![], works: vec![] } }
    /// Once a picture, after the game's and the friends'. What it returns is to be written down.
    pub fn frame(&mut self, dt: f32, work: f32, g: &mut Game) -> Vec<String> {
        let mut says = vec![];
        let Some(p) = &g.party else { return says };
        let leads = p.session.reigns();
        if let Some((step, sum)) = p.sum() && step != self.told { self.told = step; says.push(format!("trial: step {step} sum {sum:016x}")); }
        let Some(w) = &g.world else {
            if leads && g.ui.friends.mates.iter().filter(|m| m.is == Is::Here).count() > 1 { self.runs = 1; g.go_down(Some(self.seed)); }
            return says;
        };
        self.gaps.push(dt * 1000.);
        self.works.push(work * 1000.);
        let over = matches!(w.phase, Phase::Won | Phase::Lost);
        if !over && w.phase != Phase::Crossroads { self.over = 0.; return says; }
        if self.over == 0. { says.push(format!("trial: seed {} {:?} on floor {} after {:.0} s, lives {:?}", w.seed, w.phase, w.depth, w.time, (0..w.seats()).map(|k| w.seat(k).lives).collect::<Vec<_>>())); }
        self.over += dt;
        if leads && self.over > LOOKS {
            self.over = 0.;
            let a = if over { self.runs += 1; Action::Start { delver: w.delver, seed: Some(self.seed + self.runs) } } else { Action::ClimbOut };
            g.act(a);
        }
        says
    }
    /// The last word.
    pub fn sums_up(&mut self, g: &Game) -> String {
        let of = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); let at = |k: f32| v.get(((v.len().max(1) - 1) as f32 * k) as usize).copied().unwrap_or(0.); format!("half {:.1}, 95 of 100 {:.1}, 99 of 100 {:.1}, worst {:.1}", at(0.5), at(0.95), at(0.99), at(1.)) };
        let s = g.party.as_ref().map(|p| format!("at step {}, {} steps of delay", p.session.at(), p.session.delay())).unwrap_or("the party is over".into());
        format!("trial: {} pictures together, ms from one to the next: {} | of work: {} | {s}", self.gaps.len(), of(&mut self.gaps), of(&mut self.works))
    }
}
