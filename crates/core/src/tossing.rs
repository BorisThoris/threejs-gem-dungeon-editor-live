//! Whatever is carried in the satchel or on the belt can be put down again. Looked at within arm's reach, a place has it laid
//! there; past that it is thrown, and comes down where the eyes are as far as an arm sends that much weight. From then on it is
//! what lies about loose, with its own body and its own weight, and anybody's to take: see `lying`.

use crate::map::ThingKind;
use crate::nav::clear;
use crate::shards::G;
use crate::state::*;
use crate::tuning::{EYE_H, tossing::*};
use gem_matter::V;

impl World {
    /// What is in that place of the satchel leaves the hand. Says why not, if it does not.
    pub fn toss(&mut self, place: usize) -> String {
        if self.phase != Phase::Play { return String::new(); }
        let Some(item) = self.player.take_from(place) else { return "There is nothing there to throw.".into() };
        let (x, y, room) = (self.player.x, self.player.y, self.player.room.max(0) as usize);
        let i = self.set_down(ThingKind::Drop, x, y, room);
        self.floor.things[i].n = item as i32;
        // The place in the list may have been that of one taken out of the air this very step.
        self.lost.retain(|l| l.goods() != Some(i));
        self.lying.retain(|l| l.thing != i);
        self.leaves_hand(i);
        String::new()
    }
    /// How far off the floor is that the eyes are on. Nothing where they are not on the floor.
    fn looked_at(&self) -> Option<f32> { let down = -self.sim.pitch.tan(); (down > 0.).then(|| EYE_H / down) }
    /// Whether what leaves the hand now is laid down, and not thrown.
    pub fn lays_it(&self) -> bool { self.looked_at().is_some_and(|d| d < ARM) }
    /// From the player's hand to wherever they look.
    fn leaves_hand(&mut self, i: usize) {
        let (x, y) = (self.player.x, self.player.y);
        let (s, c) = self.player.face.sin_cos();
        // No further than there is room for a hand.
        let open = |far: f32| (0..=8).rev().map(|k| far * k as f32 / 8.).find(|r| clear(&self.floor, x, y, x + c * r, y + s * r, false)).unwrap_or(0.);
        let to = self.looked_at();
        let laid = self.lays_it();
        let out = open(if laid { to.unwrap_or(ARM).max(FEET) } else { HAND });
        (self.floor.things[i].x, self.floor.things[i].y) = (x + c * out, y + s * out);
        if laid {
            self.goods_sent(i, LAID, V::default(), V::default());
            return;
        }
        let fast = THROWS * self.goods_heft(i);
        let v = match to {
            // It is up for as long as it takes to get there.
            Some(d) if d < FAR => {
                let far = (d - out) * SHORT;
                let most = ((2. * G * RISES).sqrt() + (2. * G * (RISES + HIGH)).sqrt()) / G;
                let t = (far / (LOBS * self.goods_heft(i))).max(UP).min(most);
                V(c * far / t, s * far / t, G * t * 0.5 - HIGH / t)
            }
            _ => { let (up, on) = (self.sim.pitch + LIFT).sin_cos(); V(c * on * fast, s * on * fast, up * fast) }
        };
        // It turns back on itself, and so stays about where it comes down.
        self.goods_sent(i, HIGH, v, V(s, -c, 0.) * TURNS);
        if let Some(l) = self.lost.iter_mut().find(|l| l.goods() == Some(i)).and_then(|l| l.shard.as_mut()) { l.sent_by_you(); }
        self.emit(Ev::Thrown, x, y, 0.);
    }
}
