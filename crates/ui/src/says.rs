//! What is said, to read. It stands over the head of whoever says it, and at the foot of the picture where that cannot be seen.

use crate::draw::*;
use crate::hud::side;
use crate::sheet::{Face, Nine, Sheet};
use crate::sights::bearing;
use crate::ui::{FOOT, Screen, Ui};
use crate::*;
use gem_core::tuning::EYE_H;
use gem_core::{Mode, Phase};

/// So high over the strip that it is clear of the face and of the crouch and what is set, which stand up from it.
pub(crate) const ABOVE: f32 = 26.;
/// Letters in a row, and rows at once.
const LETTERS: usize = 40;
const ROWS: usize = 2;
/// Tiles to which it is written at full strength, and from where on it is gone.
const NEAR: f32 = 14.;
const GONE: f32 = 17.;
/// Pixels it may be pushed away from its head before it goes below.
const STRAYS: f32 = 60.;
/// Seconds a head must be hidden before what it says goes below, and be seen before it comes back up.
const HIDDEN: f32 = 0.25;
/// Seconds in which the text comes after its head, by about two thirds.
const TRAILS: f32 = 0.07;
/// Fewer letters than this, cut off, say nothing.
const HEARD: usize = 9;
/// Who can be written of at once.
const MOST: usize = 3;
/// Clear pixels from the edge of a plate to its letters, and between a plate and anything else.
const EDGE: f32 = 6.;
const CLEAR: f32 = 2.;
/// A whisper is dimmer than what is said aloud, and can still be read over a white wall.
const LOW: Color = [190, 177, 152, 255];
/// How far a shout is thrown up, in pixels, and for how many seconds it jolts.
const JOLT: f32 = 3.;
const JOLTS: f32 = 0.3;

/// How long it stays to be read once the last of so many letters is there, in seconds.
fn stays(letters: usize) -> f32 { (1. + letters as f32 / 15.).clamp(1.5, 7.) }

/// What fits at once, as letters counted from the beginning: from where, to where, and its rows.
#[derive(Clone, PartialEq, Debug)]
struct Page { from: usize, to: usize, rows: Vec<(usize, usize)> }
/// Parts a line into what is shown at once. `fits` says whether so many letters go into a row.
fn pages(text: &[char], rows: usize, fits: &dyn Fn(usize, usize) -> bool) -> Vec<Page> {
    let mut words: Vec<(usize, usize)> = vec![];
    for (i, c) in text.iter().enumerate() {
        if *c == ' ' { continue; }
        match words.last_mut() { Some(w) if w.1 == i => w.1 = i + 1, _ => words.push((i, i + 1)) }
    }
    let fits = |a: usize, b: usize| b - a <= LETTERS && fits(a, b);
    let (mut out, mut i) = (vec![], 0);
    while i < words.len() {
        let mut lines: Vec<(usize, usize)> = vec![];
        let mut n = i;
        while n < words.len() && lines.len() < rows {
            let from = n;
            n += 1;
            while n < words.len() && fits(words[from].0, words[n].1) { n += 1; }
            lines.push((from, n));
        }
        if n < words.len() {
            // Better to stop where a sentence does, if that is not too soon.
            let half = (words[i].0 + words[n - 1].1) / 2;
            if let Some(k) = (i..n).rev().find(|k| words[*k].1 >= half && matches!(text[words[*k].1 - 1], '.' | '!' | '?' | '…' | '—')) { n = k + 1; }
            lines.retain(|l| l.0 < n);
            if let Some(l) = lines.last_mut() { l.1 = l.1.min(n); }
        }
        // Two rows are about as long as each other.
        if lines.len() == 2 {
            let long = |a: usize, b: usize| words[b - 1].1 - words[a].0;
            let at = (i + 1..n).filter(|k| fits(words[i].0, words[k - 1].1) && fits(words[*k].0, words[n - 1].1)).min_by_key(|k| long(i, *k).max(long(*k, n)));
            if let Some(k) = at { lines = vec![(i, k), (k, n)]; }
        }
        out.push(Page { from: words[i].0, to: words[n - 1].1, rows: lines.iter().map(|l| (words[l.0].0, words[l.1 - 1].1)).collect() });
        i = n;
    }
    out
}

/// One line of somebody's, from its first letter until it has been read.
struct Said {
    who: String, mob: u32, at: f64, text: Vec<char>, spoken: usize, left: f32, loud: Loud, afraid: bool, over_menu: bool,
    /// Whether it is still being said, and for how many seconds it has been written.
    goes: bool, age: f32,
    /// The letter at which the page that is shown begins, and how long that has been up, and how long all of it.
    page: usize, up: f32, read: f32,
    /// Where the head was on the screen, how far from there the plate went, and whether it stands over it.
    head: Option<(f32, f32)>, off: (f32, f32), over: bool, /// Seconds for which it ought to have been the other way.
    other: f32,
}

#[derive(Default)]
pub(crate) struct Says { all: Vec<Said>, /// Which floor of which run it was said on.
    place: Option<(u32, u32, u32)>, /// From which of the pieces drawn on nothing may be covered.
    from: usize, /// When the notice came that somebody says aloud: it need not stand at the top as well.
    pub voiced: Option<f32>, /// Where the hints at the foot of a menu begin, from the left.
    pub hints: f32,
    #[cfg(test)] pub(crate) plates: Vec<(u32, R, bool)> }

impl Says {
    pub fn keeps(&mut self, pen: &Pen) { self.from = pen.out.len(); }

    /// Whether the left of the foot of a menu is wanted for what is said.
    pub fn over_a_menu(&self, s: &Settings) -> bool { s.subtitles && self.all.iter().any(|e| e.over_menu) }
    /// Takes in what can be heard now.
    pub fn hears(&mut self, ctx: &Ctx) {
        self.hints = ctx.w;
        let place = ctx.world.filter(|w| w.phase == Phase::Play).map(|w| (w.seed, w.depth, w.cycle));
        if place != self.place { (self.all, self.place, self.voiced) = (vec![], place, None); }
        if place.is_none() { return; }
        let now = ctx.speech.as_ref().filter(|s| !s.text.is_empty() && (!ctx.paused || s.over_menu));
        // While all stands still nobody has been cut off.
        if ctx.paused && now.is_none() { return; }
        for e in &mut self.all {
            if !e.goes || now.is_some_and(|s| s.mob == e.mob && s.at == e.at) { continue; }
            e.goes = false;
            if e.spoken >= e.text.len() { continue; }
            if e.left <= ctx.dt.max(0.05) { e.spoken = e.text.len(); continue; }
            // It stops where the noise did.
            e.text.truncate(e.spoken);
            while e.text.last().is_some_and(|c| !c.is_alphanumeric()) { e.text.pop(); }
            if e.text.len() < HEARD { e.text.clear(); } else { e.text.push('—'); }
            e.spoken = e.text.len();
        }
        self.all.retain(|e| !e.text.is_empty());
        let Some(s) = now else { return };
        if let Some(w) = ctx.world && gem_core::folk::voice::aloud(&w.notice) == Some(s.text) { self.voiced = Some(w.notice_at); }
        let text = s.text.chars().collect::<Vec<_>>();
        let spoken = s.spoken.min(text.len());
        if let Some(e) = self.all.iter_mut().find(|e| e.mob == s.mob && e.at == s.at) {
            (e.spoken, e.text, e.left) = (spoken, text, s.left);
            return;
        }
        self.all.retain(|e| e.mob != s.mob);
        if self.all.len() == MOST { self.all.remove(0); }
        self.all.push(Said { who: s.who.into(), mob: s.mob, at: s.at, text, spoken, left: s.left, loud: s.loud, afraid: s.afraid, over_menu: s.over_menu, goes: true, age: 0., page: 0, up: 0., read: 0., head: None, off: (0., 0.), over: false, other: f32::MAX });
    }
}

/// Where something is drawn already, in cells of four pixels, so that a free place is found at once.
struct Taken { wide: usize, high: usize, sums: Vec<u32> }
const CELL: f32 = 4.;
impl Taken {
    fn new(w: f32, h: f32, of: impl Iterator<Item = R>) -> Taken {
        let (wide, high) = ((w / CELL).ceil() as usize, (h / CELL).ceil() as usize);
        let mut t = Taken { wide, high, sums: vec![0; (wide + 1) * (high + 1)] };
        for b in of {
            let (x0, y0, x1, y1) = t.cells(b);
            for y in y0..y1 { for x in x0..x1 { t.sums[(y + 1) * (wide + 1) + x + 1] = 1; } }
        }
        for y in 1..=high { for x in 1..=wide {
            let i = y * (wide + 1) + x;
            t.sums[i] += t.sums[i - 1] + t.sums[i - wide - 1] - t.sums[i - wide - 2];
        } }
        t
    }
    fn cells(&self, b: R) -> (usize, usize, usize, usize) {
        let c = |v: f32, most: usize| (v.max(0.) as usize).min(most);
        (c((b.x / CELL).floor(), self.wide), c((b.y / CELL).floor(), self.high), c((b.right() / CELL).ceil(), self.wide), c((b.bottom() / CELL).ceil(), self.high))
    }
    fn free(&self, b: R) -> bool {
        let (x0, y0, x1, y1) = self.cells(b);
        let at = |x: usize, y: usize| self.sums[y * (self.wide + 1) + x];
        at(x1.max(x0), y1.max(y0)) + at(x0, y0) == at(x1.max(x0), y0) + at(x0, y1.max(y0))
    }
    /// The free place inside `room` that is nearest to where `b` is wanted, and rather by where it went last. Unless it `sinks` it is no lower.
    fn nearest(&self, b: R, room: R, last: (f32, f32), most: f32, sinks: bool) -> Option<R> {
        let held = |x: f32, y: f32| r(x.min(room.right() - b.w).max(room.x).round(), y.min(room.bottom() - b.h).max(room.y).round(), b.w, b.h);
        if b.w > room.w || b.h > room.h { return None; }
        let mut best: Option<(f32, R)> = None;
        let n = (most / CELL).ceil() as i32;
        // Whatever stands over a head does not come down upon it.
        let low = held(b.x, b.y).y;
        // From the middle outwards, until nothing further out can be better.
        for ring in 0..=n { if best.as_ref().is_some_and(|k| k.0 < (ring - 1) as f32 * CELL) { break; } for j in -ring..=ring { for i in (-ring..=ring).step_by(if j.abs() == ring { 1 } else { 2 * ring as usize }) {
            let to = held(b.x + i as f32 * CELL, b.y + j as f32 * CELL);
            let (x, y) = (to.x - b.x, to.y - b.y);
            let far = x.hypot(y);
            if far > most || !sinks && to.y > low { continue; }
            let cost = far + 0.4 * (x - last.0).hypot(y - last.1);
            if best.as_ref().is_none_or(|k| cost < k.0) && self.free(to.inset(-CLEAR)) { best = Some((cost, to)); }
        } } }
        best.map(|k| k.1)
    }
}

/// The face, and from one of its rows to the next.
fn face(loud: Loud) -> (&'static Face, f32) {
    let s = Sheet::get();
    match loud { Loud::Whispered => (&s.small, LINE - 1.), Loud::Said => (&s.body, LINE), Loud::Shouted => (&s.big, LINE + 3.) }
}

impl Ui {
    /// What somebody says, last of all, so that it finds out what it may not cover.
    pub(crate) fn speech(&mut self, ctx: &Ctx, s: &Settings, pen: &mut Pen) {
        #[cfg(test)] { self.says.plates.clear(); }
        if !s.subtitles { self.says.all.clear(); return; }
        let Some(w) = ctx.world else { return };
        let in_hud = self.base == Screen::Hud;
        if !in_hud && !ctx.paused { return; }
        let moves = s.shake && !s.calm;
        let touch = ctx.device == Device::Touch || s.touch_controls;
        // What washes over all of the picture is no thing in it.
        let screen = r(0., 0., ctx.w, ctx.h);
        let foot = r(0., ctx.h - strip(ctx.w), ctx.w, strip(ctx.w));
        let (cx, cy) = ((ctx.w / 2.).round(), (ctx.h / 2.).round());
        let aim = r(cx - 20., ((cy - 16.) / CELL).floor() * CELL, 40., 32.);
        let mut taken: Vec<R> = vec![];
        let room = r(4., 4., ctx.w - 8., foot.y - 8.);
        if in_hud {
            taken.push(aim);
            taken.extend(pen.out[self.says.from.min(pen.out.len())..].iter().map(|q| r(q.x, q.y, q.w, q.h)).filter(|b| b.w * b.h < ctx.w * ctx.h / 5.).map(|b| b.and(screen)).filter(|b| b.w > 0. && b.h > 0.));
        }
        let mut below = false;
        let mut n = self.says.all.len();
        while n > 0 {
            n -= 1;
            // The hints of a menu stand at the right of its foot. What is said has the rest of that.
            let end = self.says.hints - 10.;
            let e = &mut self.says.all[n];
            if !in_hud && !e.over_menu { continue; }
            let (f, line) = face(e.loud);
            let name = pen.long(&pen.sheet.small, &e.who);
            let (rows, widest) = if in_hud { (ROWS, (if touch { 210f32 } else { 250. }).min(ctx.w - 24.) - 2. * EDGE) } else { (1, end - 16. - name) };
            let long = |a: usize, b: usize| { let mut x = 0.; for i in a..b { x += f.advance(e.text[i], e.text[a..b].get(i + 1 - a).copied()); } x };
            let all = pages(&e.text, rows, &|a, b| long(a, b) <= widest);
            if all.is_empty() { continue; }
            // On to the next once the voice is past this one and it has been read.
            e.age += ctx.dt;
            e.up += ctx.dt;
            let mut k = all.iter().rposition(|p| p.from <= e.page).unwrap_or(0);
            if k + 1 < all.len() && e.spoken > all[k + 1].from && e.up >= stays(all[k].to - all[k].from) { k += 1; e.up = 0.; }
            e.page = all[k].from;
            let p = &all[k];
            if k + 1 == all.len() && e.spoken >= e.text.len() { e.read += ctx.dt; }
            let last = stays(p.to - p.from);
            if e.read >= last { self.says.all.remove(n); continue; }

            let m = w.mobs.iter().find(|m| m.id == e.mob && !m.gone);
            let far = m.map_or(0., |m| (m.x - w.player.x).hypot(m.y - w.player.y));
            let strength = ((GONE - far) / (GONE - NEAR)).clamp(0., 1.) * ((last - e.read) / 0.25).clamp(0., 1.);
            let wide = p.rows.iter().map(|q| long(q.0, q.1)).fold(name, f32::max).ceil() + 2. * EDGE;
            let high = 10. + p.rows.len() as f32 * line + 2. * EDGE - 3.;

            // Over the head, if that can be seen from here and there is room by it.
            let mut place = None;
            if in_hud {
                let mut seen = false;
                if let Some(m) = m.filter(|m| s.over_heads && !self.ground.bag.is_some() && m.mode != Mode::Dead) {
                    let ground = w.floor.ground_at(m.x, m.y);
                    let up = m.top() + if w.floor.tall { m.z - ground } else { 0. };
                    let (x, y) = (ctx.to_screen)(m.x, m.y, up);
                    let on = x.is_finite() && y.is_finite() && x >= 0. && x <= ctx.w && y >= -8. && y < foot.y;
                    let eye = (w.player.x, w.player.y, if w.floor.tall { w.player.z } else { w.floor.ground_at(w.player.x, w.player.y) } + w.player.eyes().min(EYE_H));
                    let clear = on && gem_core::nav::sees(&w.floor, eye, (m.x, m.y, ground + up - 0.2), false);
                    if on {
                        let t = 1. - (-ctx.dt / TRAILS).exp();
                        let at = e.head.map_or((x, y), |h| (h.0 + (x - h.0) * t, h.1 + (y - h.1) * t));
                        e.head = Some(at);
                        let b = r((at.0 - wide / 2.).round(), (at.1 - 5. - high).round(), wide, high);
                        // A shout is thrown up and comes down again, and needs that much room.
                        let more = if e.loud == Loud::Shouted { JOLT } else { 0. };
                        let mut grown = r(b.x, b.y - more, b.w, b.h + more);
                        // It makes way for the middle of the sight before it comes there, and so without a leap.
                        let clear_of = aim.y - CLEAR - grown.h;
                        if grown.y > clear_of && grown.y < aim.bottom() + CLEAR {
                            let gap = (grown.x - aim.right()).max(aim.x - grown.right()).max(0.);
                            grown.y = (grown.y + (clear_of - grown.y) * (1. - gap / 48.).clamp(0., 1.)).round();
                        }
                        let t = Taken::new(ctx.w, ctx.h, taken.iter().copied());
                        place = t.nearest(grown, room, e.off, STRAYS, false).map(|to| { e.off = (to.x - grown.x, to.y - grown.y); r(to.x, to.y + more, b.w, b.h) });
                        seen = clear;
                    } else { e.head = None; }
                }
                // Hidden for a moment is not hidden, and a glimpse is not seen.
                e.other = if seen == e.over { 0. } else { e.other + ctx.dt };
                if place.is_none() { e.over = false; } else if e.other >= HIDDEN { e.over = seen; e.other = 0.; }
                if !e.over { place = None; }
            }
            if strength <= 0. { continue; }
            pen.alpha = strength;
            let ink = match e.loud { Loud::Whispered => LOW, Loud::Said => TEXT, Loud::Shouted => PALE };
            // Fear is in every letter, each on its own.
            let (afraid, beat) = (e.afraid && moves, (ctx.time * 14.) as u32);
            let trembles = |i: usize| if afraid && (i as u32).wrapping_mul(0x9e37_79b1).wrapping_add(beat.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0xc2b2_ae35) >> 29 == 0 { -1. } else { 0. };
            let shown = |a: usize, b: usize| e.text[a..b.min(e.spoken).max(a)].iter().collect::<String>();
            if !in_hud {
                if below || end < 90. { pen.alpha = 1.; continue; }
                below = true;
                let y = ctx.h - FOOT + 6.;
                pen.letters(&pen.sheet.small, (8., y), &e.who, GOLD, |_| 0.);
                let q = p.rows[0];
                pen.letters(f, (8. + name + 6., y), &shown(q.0, q.1), ink, trembles);
                pen.alpha = 1.;
                continue;
            }
            let over = place.is_some();
            // Low in the middle, over the strip, and only the last that spoke.
            if !over {
                if std::mem::replace(&mut below, true) { pen.alpha = 1.; continue; }
                let wide = wide.max(name + 14. + 2. * EDGE);
                let b = r(((ctx.w - wide) / 2.).round(), (foot.y - ABOVE - high).round(), wide, high);
                place = Taken::new(ctx.w, ctx.h, taken.iter().copied()).nearest(b, room, (0., 0.), ctx.h / 2., true);
            }
            let Some(b) = place else { pen.alpha = 1.; continue };
            let jolt = if e.loud == Loud::Shouted && moves && over && e.age < JOLTS { (JOLT * (1. - e.age / JOLTS) * (e.age / JOLTS * 9.).cos().abs()).round() } else { 0. };
            taken.push(r(b.x, b.y - JOLT, b.w, b.h + JOLT));
            #[cfg(test)] { self.says.plates.push((e.mob, b, over)); }
            let b = b.moved(0., -jolt);
            pen.nine(Nine::Tag, b, WHITE);
            let mut x = b.x + EDGE;
            if !over && let Some(m) = m { pen.icon_mid(side(bearing(ctx, w, m.x, m.y), far), r(x, b.y + EDGE - 1., 9., 8.), WHITE); x += 13.; }
            pen.letters(&pen.sheet.small, (x, b.y + EDGE), &e.who, GOLD, |_| 0.);
            for (i, q) in p.rows.iter().enumerate() {
                let y = b.y + EDGE + 10. + i as f32 * line;
                pen.letters(f, (b.x + EDGE, y), &shown(q.0, q.1), ink, |i| trembles(i + q.0));
            }
            pen.alpha = 1.;
        }
    }
}

#[cfg(test)]
#[path = "tests/says.rs"]
pub(crate) mod tests;
