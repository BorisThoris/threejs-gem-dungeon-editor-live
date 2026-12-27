//! The session at whoever orders things.

use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

/// How long somebody may be unheard before they are only told now and then where things stand.
const QUIET: u64 = 2000;

/// Stands for a key where others see it.
pub fn stands_for(key: u64) -> u64 { let mut h = DefaultHasher::new(); (key, "key").hash(&mut h); h.finish() }

impl<W: Party> Session<W> {
    fn cookie(&self, of: Peer, attempt: Option<u64>) -> u64 {
        let mut h = DefaultHasher::new();
        (self.who.dice, of, self.who.dice).hash(&mut h);
        if let Some(attempt) = attempt { attempt.hash(&mut h); }
        h.finish() | 1
    }

    fn turns_away(&self, world: Option<&W>) -> Option<Why> {
        match self.opens {
            Opens::Never => Some(Why::Shut),
            opens if opens.courtyard() && !world.is_some_and(W::courtyard_open) => Some(Why::Courtyard),
            _ => None,
        }
    }

    pub(super) fn courtyard_door(&mut self, world: Option<&W>, line: &mut dyn Line) {
        self.door.tends(self.now);
        if self.opens != Opens::CourtyardKnock { self.door.shuts(Why::Shut, line); }
        else if let Some(why) = self.turns_away(world) { self.door.shuts(why, line); }
    }

    /// Somebody at the door. Nothing is remembered of them until they have said the cookie, so nobody can fill the house with
    /// names that are not there; and no answer is longer than the question.
    pub(super) fn knocked(&mut self, from: Peer, attempt: Option<u64>, rules: u64, key: u64, cookie: u64, delver: Delver, name: String, world: Option<&W>, line: &mut dyn Line) {
        let mut say = |p: Packet| line.send(from, &p.write());
        let no = |reason| attempt.map_or(Packet::No(reason), |attempt| Packet::HeardAt { attempt, reason: Some(reason) });
        if rules != self.who.rules { return say(no(Why::Rules)); }
        let wanted = self.cookie(from, attempt);
        if cookie != wanted { return say(Packet::Cookie(wanted)); }
        let key = stands_for(key);
        let known = (0..SEATS).find(|k| self.seats[*k].as_ref().is_some_and(|s| s.sits.key == key));
        let seat = match known {
            Some(k) => {
                let now = self.now;
                let s = self.seats[k].as_mut().expect("just seen");
                // A Steam seat may only be recovered by the account that came in.
                if s.sits.peer != from && (attempt.is_some() || s.sits.peer.door == 0 && s.sits.peer.at != 0) { return say(no(Why::Declined)); }
                // Another word from the same place is the same knock. From anywhere else, or after a while, they have begun anew.
                if s.sits.peer != from || s.last > 0 {
                    let sits = Sits { peer: from, state: if s.sits.body { State::Away } else { State::Coming }, ..s.sits.clone() };
                    let was = s.sits.state;
                    *s = Seat::new(sits, now);
                    if was == State::Plays { self.told.push(Told::Away(k)); }
                    self.rolls = 3;
                }
                k
            }
            None => {
                if let Some(why) = self.turns_away(world) { return say(no(why)); }
                let Some(k) = (0..SEATS).find(|k| *k != self.me && self.seats[*k].is_none()) else { return say(no(Why::Full)) };
                if self.opens == Opens::CourtyardKnock {
                    use super::door::Answer;
                    let Some(attempt) = attempt else { return say(no(Why::RequestOnly)); };
                    if self.seats.iter().flatten().any(|s| s.sits.peer == from) { return say(no(Why::Declined)); }
                    match self.door.knocks(from, attempt, key, delver, name.clone(), self.now) {
                        Answer::Waiting => return say(Packet::HeardAt { attempt, reason: None }),
                        Answer::No(why) => return say(no(why)),
                        Answer::Granted => {}
                    }
                } else if attempt.is_some() { return say(no(Why::Shut)); }
                self.seats[k] = Some(Seat::new(Sits { peer: from, key, delver, name, state: State::Coming, body: false, ready: false }, self.now));
                self.told.push(Told::Knocked(k));
                self.rolls = 3;
                k
            }
        };
        say(Packet::Come { cookie, secret: self.secret, seat, reign: self.reign });
    }

    pub(super) fn guest_said(&mut self, k: usize, t: Turn, world: Option<&W>, line: &mut dyn Line) {
        let (cur, now, delay) = (self.cur, self.now, self.delay);
        let closed = if self.seats[k].as_ref().is_some_and(|s| !s.sits.body) { self.turns_away(world) } else { None };
        let Some(s) = &mut self.seats[k] else { return };
        if t.no <= s.last { return; }
        (s.last, s.heard) = (t.no, now);
        if !s.fresh {
            // The first word to a new host: what they were with the old one they still are.
            s.fresh = true;
            // Somebody who had been let in, and the word that they come has died with the old host, has no body yet.
            let begun = t.since <= self.streams[k].last() + 1;
            s.sits.body &= begun;
            if t.since != 0 && begun && s.sits.state == State::Plays { s.since = t.since; } else if s.sits.state == State::Plays { s.sits.state = State::Away; s.since_away = now; }
            s.needs = s.sits.state != State::Plays;
        }
        for (a, (new, has)) in s.acks.iter_mut().zip(t.acks.iter().zip(&self.streams)) { *a = (*new).min(has.last()); }
        s.lost = t.lost;
        if let Some((delver, ready)) = t.wants && !s.sits.body && (delver, ready) != (s.sits.delver, s.sits.ready) { (s.sits.delver, s.sits.ready, self.rolls) = (delver, ready, 3); }
        if let (Some(o), Some(g)) = (&mut s.offer, t.got) { if g.id == o.id { o.got = g; } }
        if s.offer.as_ref().is_some_and(|o| !t.lost && t.base == o.step) {
            // They have read it.
            (s.offer, s.needs, s.mark, s.alike) = (None, false, None, t.base);
            if s.sits.state == State::Plays { self.told.push(Told::Mended(k)); }
        } else if t.lost {
            // Whoever has all of it and still has no world could not read it.
            if s.offer.as_ref().is_some_and(|o| o.got.first as usize >= o.sent.len()) { s.offer = None; }
            s.needs = true;
        }
        if s.sits.state == State::Plays && t.since == s.since && s.since != 0 {
            (s.spare, s.usual) = ((t.spare != 127).then_some(t.spare as i32), gauge::unpack(t.usual));
            for r in t.runs { if r.seat == k && r.items.iter().all(Item::own) { self.streams[k].join(r.from, r.items, cur + AHEAD); } }
            if !s.needs && let Some(m) = t.mark { s.mark = Some(m); }
        } else if s.sits.state != State::Plays && !s.needs && !t.lost && t.near && t.cur.saturating_add(AHEAD) > cur {
            if let Some(why) = closed { return self.refuses(k, why, line); }
            // Near enough. There has to be time for them to hear from which step on they count, and to say what they do in it.
            let since = self.streams[k].last().max(cur + delay) + LEAD + 1;
            while self.streams[k].last() + 2 < since { self.streams[k].push(Item::only(Note::Still)); }
            let note = if s.sits.body { Note::Still } else if self.opens.courtyard() { Note::Crosses(s.sits.delver) } else { Note::Comes(s.sits.delver) };
            self.streams[k].push(Item::only(note));
            if !matches!(note, Note::Crosses(_)) { self.told.push(if s.sits.body { Told::Back(k) } else { Told::Came(k) }); }
            (s.sits.state, s.sits.body, s.since, s.patience) = (State::Plays, true, since, s.patience.max(PATIENCE_LEAST));
            self.rolls = 3;
        }
    }

    pub(super) fn host_turn(&mut self, world: &mut Option<W>, line: &mut dyn Line) {
        let passed = (self.now - self.was) as f32;
        if let Some(why) = self.turns_away(world.as_ref()) {
            for k in 0..SEATS { if self.seats[k].as_ref().is_some_and(|s| !s.sits.body) { self.refuses(k, why, line); } }
        }
        for k in 0..SEATS {
            let late = self.streams[k].last() <= self.cur;
            let Some(s) = &mut self.seats[k] else { continue };
            match s.sits.state {
                State::Coming if self.opens.courtyard() && self.now - s.knocks_at > COURTYARD_FOR => { self.refuses(k, Why::Broken, line); continue; }
                State::Coming => if self.now - s.heard > COMING_FOR { self.goes(k); continue; },
                State::Away => if self.now - s.since_away > LEFT_FOR { self.goes(k); continue; },
                State::Plays if late => { s.patience -= passed; if s.patience < 0. { self.away(k); continue; } }
                _ => {}
            }
            if s.sits.state != State::Plays || !late { s.patience = (s.patience + passed * PATIENCE_BACK).min(PATIENCE); }
        }
        // Whoever is not there does nothing, as far ahead as the host itself has said what it does.
        for k in (0..SEATS).filter(|k| *k != self.me) {
            if self.seats[k].as_ref().is_some_and(|s| s.sits.state == State::Plays) { continue; }
            while self.streams[k].last() < self.cur + self.delay { self.streams[k].push(Item::only(Note::Still)); }
        }
        self.holds_against();
        if let Some(w) = world { self.offers(w, line); }
        self.weighs();
    }
    /// Not heard in time. What they have said so far still counts, nothing after it does.
    fn away(&mut self, k: usize) {
        let now = self.now;
        if let Some(s) = &mut self.seats[k] {
            (s.sits.state, s.since, s.needs, s.offer, s.since_away, s.spare, s.usual, s.mark) = (State::Away, 0, true, None, now, None, None, None);
            self.told.push(Told::Away(k));
            self.rolls = 3;
        }
    }
    /// Gone for good, with their body if they had one.
    pub(super) fn goes(&mut self, k: usize) {
        let Some(s) = self.seats[k].take() else { return };
        if s.sits.body { self.streams[k].push(Item::only(Note::Goes)); }
        self.told.push(Told::Went(k));
        self.rolls = 3;
    }
    /// Sends somebody away. They can knock again.
    pub fn send_off(&mut self, seat: usize, line: &mut dyn Line) {
        if !self.reigns() || seat == self.me { return; }
        self.refuses(seat, Why::SentOff, line);
    }
    pub(super) fn refuses(&mut self, seat: usize, why: Why, line: &mut dyn Line) {
        if let Some(s) = self.seats.get(seat).and_then(|s| s.as_ref()) {
            let bye = self.party(Said::Bye(Some(why)));
            for _ in 0..3 { line.send(s.sits.peer, &bye); }
            self.goes(seat);
        }
    }

    /// Everybody's marks against the host's own.
    fn holds_against(&mut self) {
        for (k, s) in self.seats.iter_mut().enumerate() {
            let Some(s) = s else { continue };
            let Some((step, all)) = s.mark else { continue };
            let Some(m) = self.marks.iter().find(|m| m.step == step) else { if step <= self.cur { s.mark = None; } continue };
            s.mark = None;
            if s.needs || step <= s.alike { continue; }
            if m.all == all { s.alike = step; continue; }
            self.told.push(Told::Parted { seat: k, from: s.alike, to: step, parts: vec![] });
            s.needs = true;
        }
    }
    /// A save for whoever needs one, and one save for all who need it now.
    fn offers(&mut self, w: &W, line: &mut dyn Line) {
        let first = self.streams.iter().map(|s| s.first()).max().unwrap_or(0);
        let mut made: Option<(Rc<Vec<u8>>, u64)> = None;
        for k in 0..SEATS {
            let Some(s) = &mut self.seats[k] else { continue };
            // What came after it is not kept any more: it is worth nothing.
            if s.offer.as_ref().is_some_and(|o| o.step + 1 < first) { s.offer = None; }
            if s.sits.state == State::Coming && self.opens == Opens::Stairs && s.offer.is_none() && !w.landing() { continue; }
            if !s.needs || s.offer.is_some() || self.now < s.rested || !s.fresh || s.last == 0 { continue; }
            if made.is_none() {
                let Some(text) = w.save() else { return };
                // Before it, what the host's world came to at the last mark, for whoever wants to know what was different.
                let mut o = self.marks.back().map_or("0".into(), |m| m.parts.iter().fold(m.step.to_string(), |o, p| format!("{o} {:x}", p.1)));
                o.push('\n');
                o += &text;
                if o.len() > SAVE_MOST {
                    if self.opens.courtyard() && !s.sits.body { self.refuses(k, Why::Broken, line); continue; }
                    return;
                }
                let h = sum(0, o.as_bytes());
                made = Some((Rc::new(o.into_bytes()), h));
                self.saves += 1;
            }
            let Some((bytes, sum)) = &made else { return };
            s.rested = self.now + SAVE_REST;
            s.offer = Some(Offer { id: self.saves, step: self.cur, bytes: bytes.clone(), sum: *sum, got: Got::default(), sent: vec![0; bytes.len().div_ceil(PIECE)] });
        }
    }
    /// How long an input should wait: longer as soon as somebody had to wait for one, shorter when for a long time nobody was near it.
    fn weighs(&mut self) {
        let playing = || self.seats.iter().flatten().filter(|s| s.sits.state == State::Plays);
        let all: Vec<f32> = playing().filter_map(|s| s.usual).chain(self.gauge.usual()).collect();
        self.usual = (!all.is_empty()).then(|| all.iter().sum::<f32>() / all.len() as f32);
        let Some(least) = playing().filter_map(|s| s.spare).chain(self.gauge.least()).min() else { return };
        self.grown = self.grown.saturating_add(1);
        self.shrunk = self.shrunk.map(|n| n.saturating_add(1));
        // Somebody who is not heard at all is no reason: no delay would help.
        if self.waits.is_some_and(|w| self.now - w.0 > 250) { return; }
        if least < 0 {
            self.calm = 0;
            if self.delay < DELAY_MOST && self.grown > GROWS {
                (self.delay, self.grown) = ((self.delay + (-least).min(GROWS_BY) as u32).min(DELAY_MOST), 0);
                self.gauge.anew();
                if self.shrunk.take().is_some_and(|n| n < REGRET) { self.calm_for = (self.calm_for * 2).min(CALM_MOST); }
            }
        } else if least < 2 { self.calm = 0; } else {
            self.calm += 1;
            if self.calm > self.calm_for && self.delay > DELAY_LEAST { (self.delay, self.calm, self.shrunk) = (self.delay - 1, 0, Some(0)); }
        }
    }

    pub(super) fn host_speaks(&mut self, all: bool, line: &mut dyn Line) {
        let sits = || -> [Option<Sits>; SEATS] { std::array::from_fn(|k| if k == self.me { Some(Sits { peer: Peer::default(), key: stands_for(self.who.key), delver: self.who.delver, name: packet::tidy(&self.who.name), state: State::Plays, body: true, ready: self.ready }) } else { self.seats[k].as_ref().map(|s| s.sits.clone()) }) };
        let rolls = (all || self.turns.is_multiple_of(ROLL_COMING)).then(|| self.party(Said::Roll(sits(), std::array::from_fn(|k| self.streams[k].forks))));
        let say = Turn { usual: gauge::pack(self.usual), ..self.saying() };
        let (from, turns, mut late) = (self.from(), self.turns, [false; SEATS]);
        for k in 0..SEATS {
            let Some(s) = &self.seats[k] else { continue };
            let to = s.sits.peer;
            if let Some(r) = rolls.as_ref().filter(|_| all || s.sits.state == State::Coming) { line.send(to, r); }
            if !s.fresh || self.now - s.heard > QUIET { continue; }
            // Before their first save there is nothing they could do with what happens.
            let start = s.offer.as_ref().filter(|_| s.lost).map(|o| o.step);
            let runs = if s.lost && start.is_none() { vec![] } else { (0..SEATS).filter_map(|j| {
                let after = s.acks[j].max(start.unwrap_or(0));
                let to = if j == k && s.since > 0 { self.streams[j].last().min(s.since - 1) } else { self.streams[j].last() };
                if after + 1 < self.streams[j].first() { late[k] = true; }
                (after < to).then(|| (j, after + 1, self.streams[j].after(after).take((to - after) as usize)))
            }).collect() };
            line.send(to, &packet::turn(from, &Turn { since: s.since, ..say.clone() }, runs));
            let Some(o) = &mut self.seats[k].as_mut().and_then(|s| s.offer.as_mut()) else { continue };
            let mut left = PIECES;
            for n in o.got.first as usize..o.sent.len() {
                let ahead = n - o.got.first as usize;
                if left == 0 || ahead > 256 { break; }
                if (1..=32).contains(&ahead) && o.got.after >> (ahead - 1) & 1 == 1 || o.sent[n] != 0 && turns - o.sent[n] < PIECE_AGAIN { continue; }
                (o.sent[n], left) = (turns, left - 1);
                let bytes = o.bytes[n * PIECE..o.bytes.len().min((n + 1) * PIECE)].to_vec();
                let said = Said::Piece(Piece { id: o.id, step: o.step, len: o.bytes.len() as u32, sum: o.sum, n: n as u16, bytes });
                line.send(to, &Packet::Party { secret: from.secret, seat: from.seat, reign: from.reign, said }.write());
            }
        }
        // What they lack is not kept any more.
        for k in 0..SEATS { if late[k] { match self.seats[k].as_mut() { Some(s) if s.sits.state == State::Plays => self.away(k), Some(s) => (s.offer, s.needs) = (None, true), None => {} } } }
    }

    /// The old host is gone, and it falls to this machine. `gone`: it said so itself, and will not be back.
    pub(super) fn takes_over(&mut self, gone: bool) {
        let old = self.host;
        (self.host, self.reign, self.since, self.bye) = (self.me, self.reign.saturating_add(1), 0, false);
        for s in &mut self.streams { s.forks = s.last(); }
        (self.usual, self.calm, self.rolls, self.load) = (None, 0, 3, None);
        for (k, s) in self.seats.iter_mut().enumerate() {
            let Some(s) = s else { continue };
            *s = Seat { fresh: k == old, ..Seat::new(s.sits.clone(), self.now) };
        }
        if gone { self.goes(old); } else { self.away(old); }
        self.told.push(Told::Reigns(self.me));
    }
}
