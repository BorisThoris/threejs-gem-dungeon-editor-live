//! What a creature can do, what it knows of you and what it is about: what the rules themselves would answer if they were
//! asked now. Turn to somebody, or point at them.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::{Done, Leaf, turn};
use crate::inspect::What;
use crate::state::{Mob, Mode, World};
use crate::tries::Aim;
use gem_matter::{Can, anatomy, bank::degrees};

const VIEWS: [&str; 3] = ["what it is about", "what it senses", "its body"];
#[derive(Default)]
pub(super) struct Mind { /// By id; when that one is gone, whoever is nearest.
    who: Option<u32>, view: usize }

/// Nearest first.
fn all(w: &World) -> Vec<&Mob> {
    let mut v: Vec<&Mob> = w.mobs.iter().filter(|m| !m.gone).collect();
    let far = |m: &Mob| (m.x - w.player.x).hypotenuse(m.y - w.player.y);
    v.sort_by(|a, b| far(a).against(&far(b)).then(a.id.cmp(&b.id)));
    v
}
fn compass(m: &Mob, x: f32, y: f32) -> String { let (dx, dy) = (x - m.x, y - m.y); format!("{:.1} {}", dx.hypotenuse(dy), ["E", "SE", "S", "SW", "W", "NW", "N", "NE"][((dy.arctangent2(dx) / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize]) }

impl Mind {
    fn mob<'a>(&self, w: &'a World) -> Option<&'a Mob> { let v = all(w); v.iter().find(|m| Some(m.id) == self.who).or(v.first()).copied() }
}
impl Leaf for Mind {
    fn rows(&self, w: &World) -> Vec<(&'static str, String)> { vec![("who", self.mob(w).map_or("nobody".into(), |m| format!("{:?} {}", m.kind, m.id))), ("show", VIEWS[self.view].into())] }
    fn does(&self) -> &'static str { "ask it" }
    fn turn(&mut self, w: &mut World, row: usize, by: i32) {
        if row == 1 { return turn(&mut self.view, by, VIEWS.len()); }
        let v = all(w);
        let mut i = v.iter().position(|m| Some(m.id) == self.who).unwrap_or(0);
        turn(&mut i, by, v.len());
        self.who = v.get(i).map(|m| m.id);
    }
    fn act(&mut self, w: &mut World, aim: &Aim) -> Done {
        match w.look(aim.eye, aim.dir, 12.).map(|l| l.what) { Some(What::Mob(id)) => { self.who = Some(id); Done::Nothing } _ => Done::Say("Point at a creature".into()) }
    }
    fn text(&self, w: &World) -> Vec<String> {
        let Some(m) = self.mob(w) else { return vec!["nobody is here".into()] };
        let yes = |b: bool| if b { "yes" } else { "no" };
        let a = anatomy(m.figure());
        match self.view {
            0 => {
                let mut v = vec![format!("{} for {:.1} s", format!("{:?}", m.mode).to_lowercase(), m.t.smaller(999.)), format!("{} of {} left", m.hp, m.max_hp)];
                if !matches!(m.mode, Mode::Dead) && a.organs.iter().any(|o| matches!(o.can, Can::Strike | Can::Claw)) { v.push(format!("would {}", format!("{:?}", m.best()).to_lowercase())); }
                if let Some(k) = &m.wits.want { v.push(format!("goes for food, {}", compass(m, k.x, k.y))); }
                if m.wits.wants.is_some() { v.push("wants a weapon".into()); }
                if w.time < m.wits.still_until { v.push(format!("stopped for {:.1} s", m.wits.still_until - w.time)); }
                if m.stiff() { v.push("frozen stiff".into()); }
                v
            }
            1 => vec![
                format!("you: {}", compass(m, w.player.x, w.player.y)),
                format!("blind: {}", yes(m.blind())),
                format!("could see you: {}", yes(w.sees_player(m, true))),
                m.wits.heard.map_or("heard nothing".into(), |h| format!("heard: {}", compass(m, h.0, h.1))),
            ],
            _ => {
                let mut v: Vec<String> = Can::ALL.into_iter().filter(|c| a.organs.iter().any(|o| o.can == *c)).map(|c| format!("{} {:.0}%", c.name(), m.can(c) * 100.)).collect::<Vec<_>>().chunks(2).map(|c| c.join(", ")).collect();
                if let Some(s) = m.sap() { v.push(format!("runs with {}", s.row().name)); }
                if a.runs_on > 0. { v.push(format!("goes by it, {:.0}% full", m.filled() * 100.)); }
                let hot = m.body.skin.iter().filter(|s| s.held).map(|s| s.heat).max().unwrap_or(0);
                v.push(format!("hottest {:.0} deg", degrees(hot)));
                if v.is_empty() { v.push("nothing to tell".into()); }
                v
            }
        }.into_iter().take(super::ROWS).collect()
    }
}
