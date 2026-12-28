//! A hand offered to somebody else, or a request for a pocket in their open satchel.
//! Until the other person agrees every item remains where it stood.
use gem_matter::same::Same;
use crate::{Act, Item, Phase, World};
use crate::nav::clear;
use crate::tuning::{bags::{BELT, DEEP, WIDE}, party::{SHARE_AT, SHARE_FOR}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    Offer(usize, usize, Item),
    Request(usize, usize, Item),
    Answer(u32, bool),
    Barter(crate::barter::Barter),
}

#[derive(Clone, Copy, Debug)]
pub struct HandOff {
    pub id: u32,
    pub giver: usize,
    pub receiver: usize,
    pub item: Item,
    pub bag: Option<usize>,
    pub place: usize,
    pub until: f32,
}
crate::pack::pack!(HandOff { id, giver, receiver, item, bag, place, until });

impl HandOff {
    pub fn to_ask(self) -> usize { if self.bag.is_some() { self.giver } else { self.receiver } }
}

impl World {
    pub(crate) fn can_share(&self, a: usize, b: usize) -> bool {
        if self.phase != Phase::Play || a == b || !self.stands(a) || !self.stands(b) { return false; }
        let (p, q) = (self.seat(a), self.seat(b));
        (p.x - q.x).hypotenuse(p.y - q.y) < SHARE_AT
            && (p.z - q.z).abs() < crate::heights::CLIMB
            && clear(&self.floor, p.x, p.y, q.x, q.y, false)
    }

    /// The person in front of the player who could take something from their hand.
    pub fn share_target(&self) -> Option<usize> {
        let p = &self.player;
        self.everybody().filter(|(k, _)| self.can_share(self.seated(), *k))
            .filter_map(|(k, q)| {
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let angle = crate::sim::angle_gap(dy.arctangent2(dx), p.face);
                (angle < 0.6).then_some((k, dx.hypotenuse(dy) + angle))
            }).min_by(|a, b| a.1.against(&b.1)).map(|q| q.0)
    }

    pub fn visiting_pack(&self, bag: usize) -> bool { self.visits_pack(self.seated(), bag) }

    fn visits_pack(&self, visitor: usize, bag: usize) -> bool {
        let Some(owner) = self.satchel_owner(bag) else { return false };
        if !self.can_share(visitor, owner) || self.satchel_spot(bag, 0).is_none() { return false; }
        let t = &self.floor.things[bag];
        let p = self.seat(visitor);
        let (x, y) = (p.x, p.y);
        (x - t.x).hypotenuse(y - t.y) < SHARE_AT && clear(&self.floor, x, y, t.x, t.y, false)
    }

    pub fn guest_pack(&self) -> Option<usize> {
        self.satchel_looked_at().map(|(bag, _)| bag).filter(|&bag| self.visiting_pack(bag))
    }

    fn share_body(&self, h: HandOff) -> Option<usize> {
        let bag = h.bag?;
        if self.satchel_owner(bag) != Some(h.giver) { return None; }
        self.satchel_holds(bag).into_iter().find(|&(body, place)| {
            place == h.place && self.floor.things[body].n == h.item as i32
        }).map(|q| q.0)
    }

    fn hand_off_stands(&self, h: HandOff) -> bool {
        if self.time >= h.until || !self.can_share(h.giver, h.receiver) { return false; }
        if let Some(bag) = h.bag { self.visits_pack(h.receiver, bag) && self.share_body(h).is_some() }
        else { self.seat(h.giver).at(h.place) == Some(h.item) && !matches!(self.seat(h.giver).act, Act::Attack | Act::Kick) }
    }

    pub fn share_waiting(&self) -> Option<HandOff> {
        self.party.hands.iter().copied().find(|h| h.to_ask() == self.seated() && self.hand_off_stands(*h))
    }

    pub fn hand_out(&self, seat: usize) -> Option<Item> {
        self.party.hands.iter().copied().find(|h| h.bag.is_none() && h.giver == seat && self.hand_off_stands(*h)).map(|h| h.item)
    }

    pub fn share(&mut self, command: Share) -> bool {
        let me = self.seated();
        match command {
            Share::Barter(action) => {
                if self.barter(action) { true } else { self.say("That trade can no longer be made."); false }
            }
            Share::Answer(id, yes) => {
                let Some(i) = self.party.hands.iter().position(|h| h.id == id && h.to_ask() == me) else { return false };
                let h = self.party.hands.remove(i);
                if !yes { return true; }
                if !self.hand_off_stands(h) || self.seat(h.receiver).items.len() >= self.seat(h.receiver).slots { return false; }
                if h.bag.is_some() {
                    let Some(body) = self.share_body(h) else { return false };
                    self.floor.things[body].gone = true;
                } else {
                    self.by(h.giver, |w| w.player.take_from(h.place));
                }
                self.by(h.receiver, |w| { w.player.put_in(h.item); w.say(format!("Received {}.", w.name_of(h.item))); });
                true
            }
            other => {
                let (giver, receiver, bag, place, item) = match other {
                    Share::Offer(to, slot, item) if slot < BELT => (me, to, None, slot, item),
                    Share::Request(bag, place, item) if place < WIDE * DEEP && self.visiting_pack(bag) => (self.satchel_owner(bag).unwrap(), me, Some(bag), place, item),
                    _ => return false,
                };
                let id = self.party.share_mark.wrapping_add(1);
                let h = HandOff { id, giver, receiver, bag, place, item, until: self.time + SHARE_FOR };
                if !self.hand_off_stands(h) { return false; }
                let mut hands = std::mem::take(&mut self.party.hands);
                hands.retain(|p| self.hand_off_stands(*p) && p.to_ask() != h.to_ask()
                    && (p.giver != giver || p.bag.is_some() || h.bag.is_some()));
                hands.push(h);
                self.party.hands = hands;
                self.party.share_mark = id;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input};
    use crate::tape::Between;

    fn two() -> World {
        let mut w = World::lab(7);
        w.mobs.clear();
        assert_eq!(w.joins(Delver::Courier), Some(1));
        w.lab_stand(6.5, 7.5);
        w.by(1, |w| w.lab_stand(6.5, 8.5));
        w
    }

    #[test]
    fn an_offer_remains_in_the_hand_until_the_recipient_agrees() {
        let mut w = two();
        w.player.carries([(0, Item::Healing)].into_iter(), 16);
        let offer = Between::Share(Share::Offer(1, 0, Item::Healing));
        let read = Between::from_text(&offer.text()).unwrap();
        read.on(&mut w);
        assert_eq!(w.hand_out(0), Some(Item::Healing));
        assert_eq!(w.player.at(0), Some(Item::Healing));
        let pending = w.by(1, |w| w.share_waiting().unwrap());
        assert!(!w.share(Share::Answer(pending.id, true)), "only the receiver can answer");
        assert!(w.by(1, |w| w.share(Share::Answer(pending.id, false))));
        assert_eq!(w.player.at(0), Some(Item::Healing));
        read.on(&mut w);
        let pending = w.by(1, |w| w.share_waiting().unwrap());
        // Whoever receives it has things of their own, and those stay where they are.
        let (own, free) = (w.seat(1).items.clone(), (0..).find(|p| w.seat(1).at(*p).is_none()));
        assert!(w.by(1, |w| w.share(Share::Answer(pending.id, true))));
        assert_eq!(w.player.at(0), None);
        assert_eq!(w.seat(1).find(Item::Healing), free);
        assert_eq!(w.seat(1).items.iter().copied().filter(|i| *i != Item::Healing).collect::<Vec<_>>(), own);
        assert!(!w.by(1, |w| w.share(Share::Answer(pending.id, true))));
        w.audit().unwrap();
    }

    #[test]
    fn a_visitor_can_request_a_pocket_but_cannot_take_the_pack_or_the_item() {
        let mut w = two();
        w.player.carries([(4, Item::Bomb)].into_iter(), 16);
        w.step(&Input { aim: Some(0.), bag: true, ..Default::default() });
        let bag = w.open_pack().unwrap();
        assert_eq!(w.satchel_owner(bag), Some(0));
        w.by(1, |w| {
            assert!(w.visiting_pack(bag));
            assert!(!w.satchel_on(bag).is_empty());
            let k = w.satchel_holds(bag)[0].0;
            w.lab_use(k);
            assert!(!w.floor.things[k].gone);
            assert!(w.share(Share::Request(bag, 0, Item::Bomb)));
        });
        let h = w.share_waiting().unwrap();
        assert_eq!(w.satchel_holds(bag).len(), 1);
        assert!(w.share(Share::Answer(h.id, true)));
        assert!(w.satchel_holds(bag).is_empty());
        assert!(w.seat(1).find(Item::Bomb).is_some());
        w.audit().unwrap();
    }
}
