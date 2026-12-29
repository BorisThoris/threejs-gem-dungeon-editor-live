//! What a blow carries besides its edge: the weight of the head, as much of whoever swings it as goes along, and how fast that comes.
//! Furniture is sent by it as by a boot, a latch bears it or does not, and what lies on the floor goes up.
use gem_matter::same::{Alike, Same};
use crate::map::{holds_roof, in_stone, is_breakable};
use crate::state::{Mob, World};
use crate::tuning::arms::*;

impl World {
    /// The weight behind the head of the stroke under way, in grains of stone, and its speed in tiles a second. Nothing for what shoots.
    fn head_comes(&self) -> (f32, f32) {
        let p = &self.player;
        let w = p.working_arm();
        if self.sim.fist || w.balls > 0 || p.weapon.uses_shafts() { return (0., 0.); }
        let head = p.found().map_or_else(|| crate::heft::whole(p.weapon.figure()), |k| k.weighs().0) * self.heft() * p.handling().mass;
        let heavy = p.arms.heavy();
        let (reach, arc) = if heavy { let (reach, arc, _) = p.stroke_span(); (reach, arc) } else { (w.reach, w.arc) };
        // Round as far as its arc or straight out, and what is swung down from overhead has fallen that far as well.
        let turn = 2. * arc.to_radians();
        let turn = if p.arms.special() && !p.points_first() { turn.larger(FALLS.to_radians()) } else { turn };
        // Whoever gathers for longer does not come slower for it.
        let speed = (reach * turn.larger(1.) / (p.swing_times().0.smaller(GATHERS) + COMES)).smaller(HEAD_FASTEST);
        // In a drawn blow and in a whole turn all of the body goes along. A light haft passes little of that on.
        let share = if heavy || arc >= 180. { 1. } else { BODY_BEHIND };
        (head + share * self.player_heft() * (head / HEAD_BACKED).smaller(1.).raised(2), speed)
    }
    /// How much of the blow is a push: an edge and a point go in instead.
    fn shoves(&self) -> f32 {
        let f = self.sim.force.unwrap_or_else(|| self.wields());
        if f.blunt < f.edge + f.point { 0. } else { f.blunt }
    }
    /// Weight times speed of the stroke under way, against what does not give.
    pub(crate) fn blow_carries(&self) -> f32 { let (behind, speed) = self.head_comes(); behind * speed * self.shoves() }
    /// And as much of that as goes over to something that weighs so much and is free to go.
    fn blow_momentum(&self, its: f32) -> f32 { let (behind, _) = self.head_comes(); self.blow_carries() * its / (behind + its) }

    /// Somebody alive is sent by a drawn blow as by a boot. How fast they go, what of its speed the head keeps, 0 to 1, and how much hold
    /// they have. `pace` is what the head has left of its speed. None for a light blow, and for an edge or a point, which goes in.
    pub(super) fn blow_throws(&self, m: &Mob, a: f32, pace: f32) -> Option<(f32, f32, f32)> {
        if !self.player.arms.heavy() { return None; }
        let (behind, speed) = self.head_comes();
        let speed = speed * self.shoves() * pace;
        if speed <= 0. { return None; }
        let (its, own, holds) = self.shared(speed, behind, m, a);
        Some((its, 1. - own / speed, holds))
    }

    /// What still stands after a blow goes off, goes over, or stands. What bears a roof is only struck. `d`: how far off it was met,
    /// `a` which way.
    pub(super) fn heaves_thing(&mut self, i: usize, a: f32, d: f32) {
        let t = &self.floor.things[i];
        if t.gone || !t.solid && !is_breakable(t.kind) || holds_roof(t.kind) || in_stone(t.kind) { return; }
        let (its, foot) = (self.thing_weighs(i), self.floor.foot_of(t));
        if !its.is_finite() { return; }
        let much = self.blow_momentum(its);
        if much <= 0. { return; }
        let high = (self.sight_eye(foot).2 + self.sim.pitch.tangent() * d).larger(0.);
        self.push_thing(i, a, much, high);
    }
    /// Whether the push of the blow is more than the latch of a door bears. Then it is open.
    pub(crate) fn bursts_door(&mut self, i: usize, a: f32, d: f32) -> bool {
        let (x, y) = self.floor.doors[i].center();
        if self.iced(i) || self.floor.courtyard_ward(x, y) || self.blow_carries() < self.door_bears(i) { return false; }
        let high = (self.player.eyes() + self.sim.pitch.tangent() * d).clamp(0.1, crate::map::DOOR_H);
        self.kick_open(i, a, high)
    }
    /// What lies about where a heavy blow lands goes up, as much as was in the blow.
    pub(super) fn blow_dusts(&mut self, x: f32, y: f32) {
        let much = (self.blow_carries() / DUST_FOR).smaller(DUST_MOST);
        if much < 1. { return; }
        let at = self.within(x, y);
        self.stirs_up(at, much, 1. + much * DUST_FLIES);
    }
}
