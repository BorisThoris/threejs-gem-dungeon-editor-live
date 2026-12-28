//! Snow as something to work with. It is what `snow` counts and nothing else: whoever goes through it deep and loose goes slowly,
//! and a trodden way is quick; a low blow digs it; two hands press it into a ball, which is a body of ice like any other lump and
//! is thrown and bursts by the law of whatever holds nothing but what runs (`glands`); over a tub it melts into what is in there.
//! What a roof lets go comes down on whoever stands under it.
//!
//! Not a flake comes of it or is lost by it: the hands take from the cells what the ball gives back where it bursts.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Grain};
use crate::lost::Lost;
use crate::map::ThingKind;
use crate::snow::{Flakes, whim};
use crate::state::*;
use crate::tuning::{EYE_H, drift::*, snow::{CRUMB, FULL, WHITE}, wet::{BARREL_HOLDS, CELLS, DROP}};
use gem_matter::{Figure, R, Stuff, V};

impl World {
    /// What is left of the pace of whoever goes there, by how far the foot goes in.
    pub(crate) fn snow_drags(&self, x: f32, y: f32) -> f32 {
        let f = self.snow.at(x, y);
        1. - DRAGS * ((f.deep as f32 / FULL * (1. - f.packed as f32 / 255.) - ANKLE) / (1. - ANKLE)).clamp(0., 1.)
    }
    /// Whether there is any for a low blow to go into.
    pub(crate) fn snow_meets(&self, x: f32, y: f32) -> bool {
        // Where a ball has been taken out, or a blow has been already, it is the rim that comes away: but what is wet there is struck itself.
        let r = if self.pools.at(x, y).is_some() || self.watery(x, y) { 0. } else { SPADE };
        self.snow_round(x, y, r).into_iter().any(|c| self.snow.cells[c].deep >= CRUMB as u8)
    }
    /// A low blow into it: what was packed comes loose, and what is loose flies. Says whether there was any.
    pub(crate) fn snow_dug(&mut self, x: f32, y: f32) -> bool {
        if !self.snow_meets(x, y) { return false; }
        for c in self.snow_round(x, y, SPADE) { let f = self.snow.cells[c]; self.snow.set(c, Flakes { packed: f.packed.saturating_sub(LOOSENS), ..f }); }
        self.snow_flung(x, y, SPADE, THROWN, SPADE_FLINGS);
        true
    }
    fn snow_round(&self, x: f32, y: f32, r: f32) -> Vec<usize> {
        let n = (r * CELLS as f32).ceil() as i32;
        let mut at: Vec<(f32, usize)> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i as f32 / CELLS as f32, j as f32 / CELLS as f32))).filter(|d| d.0.hypotenuse(d.1) <= r)
            .filter_map(|d| Some((d.0.hypotenuse(d.1), self.snow.cell_in(x + d.0, y + d.1)?))).collect();
        at.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        at.into_iter().map(|a| a.1).collect()
    }
    /// Where the eyes are on the snow at their feet, with enough of it for a ball.
    fn snow_before(&self) -> Option<(f32, f32)> {
        let p = &self.player;
        let down = -self.sim.pitch.tangent();
        if down <= 0. || EYE_H / down > ARM || p.found().is_some() { return None; }
        let (x, y) = (p.x + p.face.cosine() * EYE_H / down, p.y + p.face.sine() * EYE_H / down);
        let there: u32 = self.snow_round(x, y, SCOOPS).into_iter().map(|c| self.snow.cells[c].deep as u32).sum();
        (there >= BALL * CRUMB as u32 && self.level_with(x, y)).then_some((x, y))
    }
    pub(crate) fn offers_snow(&self) -> Option<Prompt> { self.snow_before().map(|(x, y)| Prompt { text: "Press a snowball".into(), x, y, ok: true }) }
    /// Two hands full, pressed, and into the hand.
    pub(crate) fn snow_pressed(&mut self) {
        let Some((x, y)) = self.snow_before() else { return };
        let mut left = BALL * CRUMB as u32;
        for c in self.snow_round(x, y, SCOOPS) {
            let f = self.snow.cells[c];
            let takes = left.smaller(f.deep as u32);
            self.snow.set(c, Flakes { deep: f.deep - takes as u8, ..f });
            left -= takes;
        }
        let id = self.lies_ball(x, y);
        self.take_up(id);
        self.player.ready_at = self.player.ready_at.larger(self.time + PRESSED_IN);
        self.emit(Ev::Tread, x, y, 0.);
    }
    fn lies_ball(&mut self, x: f32, y: f32) -> u32 {
        let body = Body::whole(Figure::Snowball);
        let Some(p) = crate::takes::Piece::of(Figure::Snowball, body) else { return 0 };
        let parts = crate::takes::in_grip(p.figure, p.grip, V::default(), R::ID, 1.);
        self.throws_piece(p.figure, p.body, parts, V(x, y, self.floor.ground_at(x, y) + 0.2), (0., 0.), None);
        self.lost.last_mut().map_or(0, |l| { (l.v, l.spin) = (V::default(), V::default()); l.id })
    }
    /// It has met something, or fell apart where it lay. As much flies as was pressed into it, by how much of it is still there.
    pub(crate) fn ball_bursts(&mut self, l: &Lost, hard: bool) {
        let n = (BALL as f32 * l.body.left as f32 / l.body.skin.len().max(1) as f32).round() as u32;
        if self.tub_takes(l.at.0, l.at.1, n) { return; }
        let (x, y) = self.within(l.at.0, l.at.1);
        if hard { for m in &mut self.mobs { if m.fightable() && m.mode != Mode::Sleep && (m.x - x).hypotenuse(m.y - y) < m.girth() + NEAR && m.girth() < HEAVY { m.reel(STINGS); } } }
        let high = l.at.2.larger(0.05);
        for k in 0..n {
            let (a, b) = (whim(l.id as usize, k as usize) * std::f32::consts::TAU, whim(l.id as usize, k as usize + 977));
            self.free(Grain::dust(x, y, high, (a.cosine() * SPLASHES * b, a.sine() * SPLASHES * b, SPLASHES * (1. - b)), Stuff::Ice, WHITE));
        }
        if hard { self.noise(x, y, crate::tuning::noise::WALK, true); }
    }
    /// Whether a tub stands on that tile.
    pub(crate) fn over_tub(&self, x: f32, y: f32) -> bool { self.floor.things.iter().any(|t| !t.gone && t.kind == ThingKind::Tub && self.floor.idx(t.x, t.y) == self.floor.idx(x, y)) }
    /// The tub that is open there.
    fn tub_at(&self, x: f32, y: f32) -> Option<usize> { self.floor.things.iter().position(|t| !t.gone && t.kind == ThingKind::Tub && (t.x - x).hypotenuse(t.y - y) < TUB) }
    /// Into an open vessel with water in it, or with nothing and in the warm: there it is water, as much as it was snow.
    fn tub_takes(&mut self, x: f32, y: f32, crumbs: u32) -> bool {
        let Some(i) = self.tub_at(x, y) else { return false };
        let mut p = self.unprop(i);
        let room = p.hole == (0., 0.) && p.left < BARREL_HOLDS && match p.holds.filter(|_| p.left > 0.) { Some(s) => s == Stuff::Water, None => self.about(x, y) > 0. };
        if room { (p.holds, p.left) = (Some(Stuff::Water), (p.left + crumbs as f32 * DROP).smaller(BARREL_HOLDS)); }
        self.props.push(p);
        if room { self.emit(Ev::Splash, x, y, 0.3); }
        room
    }
    /// So much has come down off a roof on a tile. Whoever stands there is under it: out of breath and out of light, and up again
    /// by themselves. Nobody is held by it.
    pub(crate) fn snow_buries(&mut self, tile: usize, much: u32) {
        let deep = much as f32 / FULL / (CELLS * CELLS) as f32;
        if deep < BURIES { return; }
        let long = (deep * LONG).smaller(LONGEST);
        for i in 0..self.mobs.len() { let m = &mut self.mobs[i]; if m.fightable() && !m.flies() && self.floor.idx(m.x, m.y) == tile { m.reel(long); } }
        let (x, y) = (self.player.x, self.player.y);
        if self.floor.idx(x, y) != tile { return; }
        self.sim.reels_until = self.sim.reels_until.larger(self.time + long);
        if self.player.lamp_up { (self.player.lamp_up, self.player.raise) = (false, 0.); self.goes_out(x, y, 0.); }
        self.say("The roof has let go of its snow, and you are under it.");
    }
    /// For tests: so much is left in a tub.
    pub fn lab_drains(&mut self, thing: usize, left: f32) { let mut p = self.unprop(thing); p.left = left; self.props.push(p); }
}
