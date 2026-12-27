//! The session at whoever goes by the host's word.

use super::*;

/// Saves that cannot be read before one gives up.
const TRIES: u32 = 3;
/// Turns in which a mark is said.
const SAYS: u32 = 10;

impl<W: Party> Session<W> {
    pub(super) fn knocks(&mut self, since: Option<u64>, last: u64, cookie: u64, line: &mut dyn Line) -> Went {
        let first = since.is_none();
        let since = since.unwrap_or(self.now);
        let limit = if self.waiting_for_host { KNOCK_FOR + KNOCK_ANSWER_FOR } else { KNOCK_FOR };
        if self.now - since > limit {
            self.out(if self.waiting_for_host { Why::Expired } else { Why::Silence });
            return Went::default();
        }
        if first || self.now - last >= KNOCKS {
            self.stage = Stage::Knocks { since: Some(since), last: self.now, cookie };
            let Me { rules, key, delver, name, .. } = &self.who;
            let (rules, key, delver, name) = (*rules, *key, *delver, packet::tidy(name));
            let p = if let Some(attempt) = self.knocking_at { Packet::KnockAt { attempt, rules, key, cookie, delver, name } }
                    else { Packet::Knock { rules, key, cookie, delver, name } };
            line.send(self.to, &p.write());
        }
        Went::default()
    }
    /// What comes back from the door.
    pub(super) fn answered(&mut self, p: Packet) {
        let Stage::Knocks { since, cookie: mine, .. } = self.stage else { return };
        match p {
            // At once again, with it.
            Packet::Cookie(c) => self.stage = Stage::Knocks { since, last: 0, cookie: c },
            Packet::No(w) if self.knocking_at.is_none() => self.out(w),
            Packet::HeardAt { attempt, reason } if self.knocking_at == Some(attempt) => {
                if let Some(w) = reason { self.out(w); }
                else if mine != 0 && !std::mem::replace(&mut self.waiting_for_host, true) { self.told.push(Told::WaitingForHost); }
            }
            Packet::Come { cookie, secret, seat, reign } if cookie == mine && cookie != 0 => {
                // The host's own seat is not known yet: it says so with who is there.
                (self.stage, self.secret, self.me, self.host, self.reign) = (Stage::Party, secret, seat, SEATS, reign);
                self.came_at = self.now;
            }
            _ => {}
        }
    }

    /// Who is there, by the word of whoever orders things, or of somebody who does so from now on.
    pub(super) fn rolled(&mut self, from: Peer, seat: usize, reign: u8, all: [Option<Sits>; SEATS], forks: [u32; SEATS]) {
        let mine = stands_for(self.who.key);
        if self.host == SEATS {
            if from != self.to || reign != self.reign { return; }
            self.host = seat;
        } else if self.reigns() {
            // Two think they order things: one has not been heard by the other for a while.
            let Some(s) = &self.seats[seat] else { return };
            if s.sits.peer != from || s.sits.state == State::Plays || reign < self.reign { return; }
            let others = self.seats.iter().flatten().any(|s| s.sits.state == State::Plays);
            if others && seat > self.me { self.reign = reign.saturating_add(1); self.rolls = 3; return; }
            if reign == self.reign && !others && seat > self.me { return; }
            // It has gone on alone meanwhile, and what it has of the others is what it thought itself.
            (self.lost, self.since, self.streams) = (true, 0, Default::default());
            self.follows(seat, reign);
        } else if seat != self.host || reign > self.reign {
            if reign <= self.reign { return; }
            let Some(s) = &self.seats[seat] else { return };
            // Nobody else's word as long as the host is still heard.
            if s.sits.peer != from || seat != self.host && !self.bye && self.now - self.heard() < LATELY { return; }
            if !all[self.me].as_ref().is_some_and(|m| m.key == mine) { return; }
            if seat != self.host {
                for (k, (s, to)) in self.streams.iter_mut().zip(forks).enumerate() {
                    if k == self.me || s.last() <= to { continue; }
                    // What only the old host had said beyond that has not happened. Whoever has gone by it already went wrong.
                    self.lost |= self.cur > to;
                    s.cut(to);
                }
            }
            self.follows(seat, reign);
        } else if !self.seats[seat].as_ref().is_some_and(|s| s.sits.peer == from) { return; }
        // They have taken this seat for somebody else's.
        if !all[self.me].as_ref().is_some_and(|m| m.key == mine) { return; }
        for (k, new) in all.into_iter().enumerate() {
            if k == self.me { continue; }
            let was = self.seats[k].as_ref().map(|s| s.sits.state);
            let is = new.as_ref().map(|s| s.state);
            match (was, is) {
                (a, b) if a == b => {}
                (Some(_), None) => self.told.push(Told::Went(k)),
                (Some(State::Away), Some(State::Plays)) => self.told.push(Told::Back(k)),
                (_, Some(State::Plays)) => self.told.push(Told::Came(k)),
                (_, Some(State::Away)) => self.told.push(Told::Away(k)),
                (_, Some(State::Coming)) => self.told.push(Told::Knocked(k)),
                _ => {}
            }
            let now = self.now;
            match (&mut self.seats[k], new) {
                (Some(s), Some(n)) => { let peer = if k == seat { from } else { n.peer }; s.sits = Sits { peer, ..n }; }
                (s, Some(n)) => { let peer = if k == seat { from } else { n.peer }; *s = Some(Seat::new(Sits { peer, ..n }, now)); }
                (s, None) => *s = None,
            }
        }
        if let Some(s) = &mut self.seats[seat] { s.heard = self.now; }
    }
    fn follows(&mut self, seat: usize, reign: u8) {
        let other = seat != self.host;
        (self.host, self.reign, self.bye, self.load, self.got, self.rests) = (seat, reign, false, None, Got::default(), false);
        if let Some(s) = &mut self.seats[seat] && other { s.last = 0; }
        if other { self.told.push(Told::Reigns(seat)); }
    }
    fn heard(&self) -> u64 { self.seats.get(self.host).and_then(|s| s.as_ref()).map_or(self.came_at, |s| s.heard) }

    pub(super) fn host_said(&mut self, t: Turn) {
        let Some(s) = &mut self.seats[self.host] else { return };
        if t.no <= s.last { return; }
        (s.last, s.heard) = (t.no, self.now);
        self.far = t.cur;
        self.acked = t.acks[self.me];
        self.delay = (t.delay as u32).max(DELAY_LEAST).min(DELAY_MOST);
        self.usual = gauge::unpack(t.usual);
        if t.since != self.since {
            // Inputs of this machine have counted for nothing since some step, and it has gone on as if they had.
            if self.since != 0 { (self.lost, self.load, self.got) = (true, None, Got::default()); }
            self.since = if self.lost { 0 } else { t.since };
        }
        if self.lost && self.load.is_none() { return; }
        for r in t.runs {
            let to = if r.seat != self.me || self.since == 0 { u32::MAX } else { self.since - 1 };
            self.streams[r.seat].join(r.from, r.items, to);
        }
    }

    /// A piece of a save: one that was asked for, or that the host thinks is needed here.
    pub(super) fn piece(&mut self, p: Piece, world: &mut Option<W>, went: &mut Went) {
        if p.id <= self.got.id && self.load.as_ref().is_none_or(|l| l.id != p.id) { return; }
        if self.load.as_ref().is_none_or(|l| l.id < p.id) {
            let n = (p.len as usize).div_ceil(PIECE);
            self.load = Some(Load { id: p.id, step: p.step, sum: p.sum, bytes: vec![0; p.len as usize], has: vec![false; n], first: 0 });
            // What has happened since it was taken is kept from now on, so that it is there once this is read.
            if self.lost { self.starts_after(p.step); }
        }
        let Some(l) = &mut self.load else { return };
        let n = p.n as usize;
        if (l.id, l.step, l.sum, l.bytes.len()) != (p.id, p.step, p.sum, p.len as usize) || l.has[n] { return; }
        l.bytes[n * PIECE..][..p.bytes.len()].copy_from_slice(&p.bytes);
        l.has[n] = true;
        while l.has.get(l.first) == Some(&true) { l.first += 1; }
        self.got = Got { id: l.id, first: l.first as u16, after: (0..32).filter(|k| l.has.get(l.first + 1 + k) == Some(&true)).fold(0, |b, k| b | 1 << k) };
        if l.first < l.has.len() { return; }
        let Some(l) = self.load.take() else { return };
        match self.reads(&l) {
            Some(w) => {
                self.wrong = world.replace(w).or(self.wrong.take());
                went.anew = true;
                self.starts_after(l.step);
                // One's own part too, if it is the host that says what happened in it.
                if self.since == 0 { self.streams[self.me] = Stream::from(l.step); }
                (self.cur, self.base, self.lost, self.fails) = (l.step, l.step, false, 0);
                self.gauge = Gauge::default();
                self.marks.retain(|m| m.step < l.step);
            }
            None => {
                self.fails += 1;
                (self.lost, self.since) = (true, 0);
                if self.fails >= TRIES { self.out(Why::Broken); }
            }
        }
    }
    fn starts_after(&mut self, step: u32) {
        for k in 0..SEATS { let s = &mut self.streams[k]; if step + 1 < s.first() || step > s.last() || k == self.me && self.since == 0 { *s = Stream::from(step); } }
    }
    fn reads(&mut self, l: &Load) -> Option<W> {
        if sum(0, &l.bytes) != l.sum { return None; }
        let (marks, save) = std::str::from_utf8(&l.bytes).ok()?.split_once('\n')?;
        let w = W::read(save)?;
        let mut v = marks.split(' ');
        let step: u32 = v.next()?.parse().ok()?;
        if let Some(i) = self.marks.iter().position(|m| m.step == step) {
            let (m, theirs): (&Mark, Vec<Option<u32>>) = (&self.marks[i], v.map(|n| u32::from_str_radix(n, 16).ok()).collect());
            let parts: Vec<&'static str> = m.parts.iter().enumerate().filter(|(k, p)| theirs.get(*k) != Some(&Some(p.1))).map(|(_, p)| p.0).collect();
            // It is known to have been alike a mark before that at best.
            if !parts.is_empty() { self.told.push(Told::Parted { seat: self.me, from: step.saturating_sub(EVERY), to: step, parts }); }
        }
        Some(w)
    }

    pub(super) fn guest_turn(&mut self, world: &Option<W>) {
        let gone = self.bye || self.now - self.heard() > GONE;
        if !gone { return; }
        if self.host == SEATS { return self.out(Why::Silence); }
        // The lowest seat goes on. If it does not say so, it is gone too, and the next one does.
        let before = (0..self.me).filter(|k| *k != self.host && self.seats[*k].as_ref().is_some_and(|s| s.sits.state == State::Plays)).count() as u64;
        let since = if self.bye { self.heard() } else { self.heard() + GONE };
        if self.plays() && world.is_some() { if self.now >= since + before * NEXT_IN_LINE { let bye = self.bye; self.takes_over(bye); } }
        else if self.now > since + SEATS as u64 * NEXT_IN_LINE { self.out(Why::Broken); }
    }

    pub(super) fn guest_speaks(&mut self, line: &mut dyn Line) {
        let Some(h) = self.seats.get(self.host).and_then(|s| s.as_ref()) else {
            // The host is not known by its seat yet, but it has to hear that somebody is there.
            let say = self.saying();
            return line.send(self.to, &packet::turn(self.from(), &Turn { lost: true, wants: Some((self.who.delver, self.ready)), ..say }, Vec::<(usize, u32, std::iter::Empty<&Item>)>::new()));
        };
        let mark = self.marks.back().filter(|m| !self.lost && m.step > self.base && self.cur < m.step + SAYS).map(|m| (m.step, m.all));
        let mine = &self.streams[self.me];
        let after = self.acked.max(mine.first() - 1).max(self.since.saturating_sub(1));
        let runs = if self.since != 0 && after < mine.last() { vec![(self.me, after + 1, mine.after(after))] } else { vec![] };
        let near = !self.lost && self.far <= self.cur + self.delay + NEAR;
        let t = Turn { lost: self.lost, wants: (self.base == 0).then_some((self.who.delver, self.ready)), near, since: self.since, mark, got: (self.got.id != 0).then_some(self.got), ..self.saying() };
        line.send(h.sits.peer, &packet::turn(self.from(), &t, runs));
    }
}
/// Steps behind what was last heard of the host that still are near, besides the delay.
const NEAR: u32 = 6;
