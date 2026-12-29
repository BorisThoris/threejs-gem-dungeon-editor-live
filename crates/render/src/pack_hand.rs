//! The player's own glove over the open satchel. It goes to the pocket that the interface has it at, and what is taken up goes with it:
//! until that is put down somewhere, its pocket is drawn empty. The world still owns the thing and only its picture is moved here.
use crate::{grains::Grains, hands::Hands};
use gem_core::{Item, World, lying, tuning::bags::BOTTOM};
use gem_matter::{Figure, R, V, aim};
use gem_ui::Reach;

/// How high over the leather the middle of a find is drawn that lies in its pocket.
pub(crate) const LIES: f32 = BOTTOM + 0.09;
/// How much higher it is held. What is let go of begins to settle from there.
pub(crate) const LIFTS: f32 = 0.2;
/// How far on this side of a pocket the fist is: with something in it, and empty, when it must not hide what lies there.
const GRIPS: f32 = 0.10;
const POINTS: f32 = 0.24;
/// Of what is left of its way, how much the hand makes in a second, as a power of e.
const QUICK: f32 = 16.;
/// In a party a move takes effect a little later. So many seconds the open hand waits for it, and then the find goes back.
const WAITS: f32 = 0.35;

/// What the fist is closed on: a thing out of the satchel, or one of the belt that has no body yet. `open`: seconds since it was let go.
#[derive(Clone, Copy)]
struct Held { item: Item, from: Option<usize>, body: Option<usize>, open: Option<f32> }

#[derive(Default)]
pub(crate) struct PackHand { over: Option<usize>, at: V, out: f32, held: Option<Held> }

impl PackHand {
    /// Brings it on its way. If it opens over what then stays where it was, says which that is and where the hand had it.
    pub fn follow(&mut self, w: &World, bag: usize, reach: Option<Reach>, calm: bool, dt: f32) -> Option<(usize, V)> {
        let all = w.satchel_holds(bag);
        let body = |place: usize| all.iter().find(|h| h.1 == place).map(|h| h.0);
        let reach = reach.unwrap_or_default();
        self.over = reach.over;
        let to = self.over.and_then(|place| w.satchel_spot(bag, place)).map(|(x, y)| V(x, y, LIES));
        let k = if calm { 1. } else { 1. - (-dt * QUICK).exp() };
        if let Some(to) = to { self.at = if self.out <= 0. { to } else { self.at.lerp(to, k) }; }
        self.out += (if to.is_some() { 1. } else { 0. } - self.out) * k;
        if to.is_none() && self.out < 0.01 { self.out = 0.; }

        if let Some((item, from)) = reach.holds {
            if self.held.is_none_or(|h| h.open.is_some() || (h.item, h.from) != (item, from)) {
                self.held = Some(Held { item, from, body: from.and_then(body), open: None });
            }
            return None;
        }
        let h = self.held.as_mut()?;
        let open = h.open.map_or(0., |t| t + dt);
        h.open = Some(open);
        let h = *h;
        let stays = match h.from {
            Some(from) => h.body.is_some() && body(from) == h.body,
            // From the belt it is on its way until it stands in the pocket under the hand.
            None => self.over.is_some_and(|place| !body(place).is_some_and(|k| w.floor.things[k].n == h.item as i32)),
        };
        if stays && open < WAITS && (self.over != h.from || h.from.is_none()) { return None; }
        self.held = None;
        h.body.filter(|_| stays).map(|k| (k, self.at))
    }
    /// The thing that is in the hand, and so not drawn where the world has it.
    pub fn has(&self) -> Option<usize> { self.held?.body }
    /// Where the hand had something that now stands in that pocket, if it is what it put there.
    pub fn put(&self, body: usize, place: usize) -> Option<V> {
        let h = self.held?;
        (h.body == Some(body) || h.body.is_none() && self.over == Some(place)).then_some(self.at)
    }
    /// `g`: how high the ground is there. `turn` takes something that is so tall and wide to how it lies in a pocket.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, w: &World, bag: usize, right: V, g: f32, turn: impl Fn(Figure) -> R, hands: &mut Hands, out: &mut Grains) {
        if self.out <= 0. { return; }
        let Some((_, _, stands)) = w.goods_lie(bag) else { return };
        let forward = -stands.go(V(1., 0., 0.));
        // It comes from below the picture, as the hands do that set the satchel down.
        let away = (-forward * 0.68 + right * 0.25 + V(0., 0., -0.12)) * (1. - self.out);
        let at = self.at + V(0., 0., g + LIFTS) + away;
        let held = self.held.filter(|_| self.over.is_some());
        if let Some(h) = held {
            let what = lying::look(h.item as usize, &w.lore.tint);
            crate::pack_motion::prop(out, what, at, turn(what));
        }
        // The arm comes from the right, so that it lies across as few pockets as may be.
        glove(Figure::ArmSatchelRight, at - forward * if held.is_some() { GRIPS } else { POINTS }, forward - right * 0.6, w, hands, out);
    }
}

/// A glove that is closed on something upright there, its knuckles that way and the arm behind it.
pub(crate) fn glove(what: Figure, at: V, ahead: V, w: &World, hands: &mut Hands, out: &mut Grains) {
    let turn = aim(V(0., 0., 1.), ahead);
    let sleeve = V(0., 0., -0.27);
    let scale = 0.73;
    let turn = R((turn.0 + sleeve) * scale, turn.1 * scale, turn.2 * scale);
    let body = hands.arm(what, None, &w.player, 0);
    out.body(0xff00_0000 | what as u32, what, body, 0., 0., 0., |parts, _| {
        gem_matter::pose(what, gem_matter::Act::Idle, 0., parts);
        for part in parts { part.at = at + turn.go(part.at); part.turn = turn.then(part.turn); }
    });
}
