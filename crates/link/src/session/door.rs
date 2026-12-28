//! Who waits for the courtyard owner's answer before taking a seat.

use super::*;

/// One knock to show its owner. The number belongs to this request, not the next one from the same guest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CourtyardKnock { pub id: u64, pub peer: Peer, pub name: String, pub delver: Delver }

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer { Waiting, Granted, No(Why) }

struct AtDoor {
    knock: CourtyardKnock, attempt: u64, key: u64, first: u64, heard: u64, answer: Answer,
}

impl AtDoor {
    fn fresh(&self, now: u64) -> bool { now - self.first < KNOCK_ANSWER_FOR && now - self.heard < KNOCK_HEARD_FOR }
}

#[derive(Default)]
pub(super) struct Door { next: u64, at: Vec<AtDoor> }

impl Door {
    /// What is still worth answering, in the order it came.
    pub(super) fn waiting(&self, now: u64) -> impl Iterator<Item = &CourtyardKnock> {
        self.at.iter().filter(move |r| r.answer == Answer::Waiting && r.fresh(now)).map(|r| &r.knock)
    }

    pub(super) fn answers(&mut self, id: u64, allow: bool, now: u64) -> bool {
        let Some(r) = self.at.iter_mut().find(|r| r.knock.id == id && r.answer == Answer::Waiting && r.fresh(now)) else { return false; };
        r.answer = if allow { Answer::Granted } else { Answer::No(Why::Declined) };
        true
    }

    pub(super) fn knocks(&mut self, peer: Peer, attempt: u64, key: u64, delver: Delver, name: String, now: u64) -> Answer {
        self.tends(now);
        if let Some(k) = self.at.iter().position(|r| r.knock.peer == peer) {
            let r = &mut self.at[k];
            if (r.attempt, r.key) == (attempt, key) {
                if r.answer == Answer::Waiting { r.heard = now; }
                // Once offered a seat, another knock needs a new request.
                return match r.answer { Answer::Granted => { r.answer = Answer::No(Why::Expired); Answer::Granted }, answer => answer };
            }
            if now - r.heard < KNOCK_HEARD_FOR || !matches!(r.answer, Answer::No(_)) { return Answer::No(Why::KnockBusy); }
            self.at.remove(k);
        }
        if self.at.len() >= KNOCKS_AT_DOOR { return Answer::No(Why::KnockBusy); }
        self.next += 1;
        self.at.push(AtDoor {
            knock: CourtyardKnock { id: self.next, peer, name, delver }, attempt, key, first: now, heard: now, answer: Answer::Waiting,
        });
        Answer::Waiting
    }

    pub(super) fn tends(&mut self, now: u64) {
        self.at.retain(|r| now - r.first < KNOCK_ANSWER_FOR + KNOCK_HEARD_FOR);
        for r in &mut self.at { if !r.fresh(now) && !matches!(r.answer, Answer::No(_)) { r.answer = Answer::No(Why::Expired); } }
    }

    pub(super) fn shuts(&mut self, why: Why, line: &mut dyn Line) {
        for r in &mut self.at {
            if matches!(r.answer, Answer::No(_)) { continue; }
            r.answer = Answer::No(why);
            line.send(r.knock.peer, &Packet::HeardAt { attempt: r.attempt, reason: Some(why) }.write());
        }
    }
}
