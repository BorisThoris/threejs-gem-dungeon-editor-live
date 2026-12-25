//! Focus: which control is lit, how it moves, and what was pressed. One set of rules for keys, pad, mouse and touch.
//!
//! Every control declares itself each frame with `Nav::item`. Moves are decided from where the controls stood last frame,
//! by geometry, so a grid, a column and a slider row all work without being told what they are.

use crate::Press;
use crate::draw::R;

pub type Id = u32;
#[derive(Clone, Copy, Debug)]
struct Node { #[cfg(feature = "diagnostics")] source: &'static std::panic::Location<'static>, id: Id, at: R, /// Left and right change it instead of leaving it.
    slides: bool, /// Can be pointed at, as opposed to scrolled out of sight.
    seen: R }

/// What happened to one control this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit { pub on: bool, /// Pressed: accepted, clicked or tapped.
    pub go: bool, /// -1, 0 or 1 from left and right, for controls that slide.
    pub by: i32, /// The pointer is holding it down.
    pub held: bool }

#[derive(Default)]
pub struct Nav {
    #[cfg(feature = "diagnostics")] observed: observation::Observation,
    nodes: Vec<Node>, last: Vec<Node>, pub focus: Id,
    go: Option<Id>, by: i32, grab: Option<Id>, pointer: Option<(f32, f32)>,
    /// Where the pointer went down.
    pub from: (f32, f32),
    pub sounds: Vec<u8>,
    /// The middle of whatever was pressed this frame.
    pub pressed: Option<(f32, f32)>,
    /// Focus last moved by the pointer, so the lit frame need not chase it.
    pub pointing: bool,
    /// The focus frame's own position, easing after the focus.
    pub glide: R, fresh: bool,
    /// The screen changed part way through a frame: what was declared after that belongs to the old one.
    stale: bool,
}

impl Nav {
    /// A new screen: light this control, and do not let old presses through.
    pub fn enter(&mut self, focus: Id) { self.focus = focus; self.last.clear(); self.nodes.clear(); self.go = None; self.grab = None; self.fresh = true; self.stale = true; }

    pub fn begin(&mut self, p: &Press) {
        std::mem::swap(&mut self.last, &mut self.nodes);
        self.nodes.clear();
        if std::mem::take(&mut self.stale) { self.last.clear(); }
        self.go = None;
        self.pressed = None;
        self.by = 0;
        if self.last.is_empty() { self.pointer = p.pointer; return; }
        if !self.last.iter().any(|n| n.id == self.focus) { self.focus = self.last[0].id; }
        let old = self.focus;
        // One that has only just come back, after play or a finger lifted, has not moved: it lights nothing yet.
        let moved = self.pointer.is_some() && self.pointer != p.pointer;
        // Pointer: moving over a control lights it; letting go on the one it went down on presses it.
        if let Some(at) = p.pointer {
            let over = self.last.iter().rev().find(|n| n.seen.has(at)).map(|n| n.id);
            #[cfg(feature = "diagnostics")] { self.observed.winner = over; }
            if (moved || p.down_now) && let Some(id) = over && self.grab.is_none() { self.focus = id; self.pointing = true; }
            if p.down_now { self.grab = over; self.from = at; }
            if p.up_now && self.grab.is_some() && self.grab == over { self.go = over; }
        }
        if p.up_now || (!p.held && !p.down_now) { self.grab = None; }
        self.pointer = p.pointer;
        let (dx, dy) = (p.right as i32 - p.left as i32, p.down as i32 - p.up as i32);
        let slides = self.last.iter().any(|n| n.id == self.focus && n.slides);
        if slides && dx != 0 { self.by = dx; }
        else if dx != 0 || dy != 0 { if let Some(id) = self.toward(dx, if dx != 0 { 0 } else { dy }) { self.focus = id; } self.pointing = false; }
        if p.accept { self.go = Some(self.focus); self.pointing = false; }
        if self.focus != old && self.go.is_none() { self.sounds.push(0); }
    }

    /// The nearest control that way; failing that, the one furthest back, so lists and rows wrap.
    fn toward(&self, dx: i32, dy: i32) -> Option<Id> {
        let cur = self.last.iter().find(|n| n.id == self.focus)?.at;
        let along = |a: R| if dx != 0 { (a.x, a.right()) } else { (a.y, a.bottom()) };
        let across = |a: R| if dx != 0 { (a.y, a.bottom()) } else { (a.x, a.right()) };
        let sign = (dx + dy) as f32;
        let (c0, c1) = along(cur);
        let (k0, k1) = across(cur);
        let score = |n: &Node, wrap: bool| -> Option<f32> {
            let ((a0, a1), (b0, b1)) = (along(n.at), across(n.at));
            let lead = ((a0 + a1) - (c0 + c1)) / 2. * sign;
            let gap = (b0.max(k0) - b1.min(k1)).max(0.);
            let lean = ((b0 + b1) - (k0 + k1)).abs() / 2.;
            if wrap {
                if lead >= -1. || (dx != 0 && gap > 0.) { return None; }
                Some(lead + gap * 3. + lean * 0.2)
            } else {
                if lead <= 1. { return None; }
                let clear = (if sign > 0. { a0 - c1 } else { c0 - a1 }).max(0.);
                // Sideways, only things level with this one count.
                if dx != 0 && gap > 0. && clear < 1. { return None; }
                Some(clear + gap * 3. + lean * 0.2)
            }
        };
        let best = |wrap: bool| self.last.iter().filter(|n| n.id != self.focus).filter_map(|n| score(n, wrap).map(|s| (s, n.id))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1);
        best(false).or_else(|| best(true))
    }

    /// Whether a control was pressed this frame.
    pub fn went(&self) -> bool { self.go.is_some() }
    /// Every control: where it is, and what of it can be pointed at.
    #[cfg(test)]
    pub fn all(&self) -> Vec<(Id, R, R)> { self.nodes.iter().map(|n| (n.id, n.at, n.seen)).collect() }
    #[cfg_attr(feature = "diagnostics", track_caller)]
    pub fn item(&mut self, id: Id, at: R, clip: Option<R>) -> Hit { self.add(id, at, clip, false) }
    #[cfg_attr(feature = "diagnostics", track_caller)]
    pub fn slider(&mut self, id: Id, at: R, clip: Option<R>) -> Hit { self.add(id, at, clip, true) }
    #[cfg_attr(feature = "diagnostics", track_caller)]
    fn add(&mut self, id: Id, at: R, clip: Option<R>, slides: bool) -> Hit {
        self.nodes.push(Node { #[cfg(feature = "diagnostics")] source: std::panic::Location::caller(), id, at, slides, seen: clip.map_or(at, |c| at.and(c)) });
        let on = self.focus == id;
        if self.go == Some(id) { self.pressed = Some(at.mid()); }
        Hit { on, go: self.go == Some(id), by: if on { self.by } else { 0 }, held: self.grab == Some(id) }
    }
    pub fn at(&self, id: Id) -> Option<R> { self.nodes.iter().chain(&self.last).find(|n| n.id == id).map(|n| n.at) }

    /// Moves the lit frame towards the focused control; returns where to draw it.
    pub fn settle(&mut self, dt: f32) -> Option<R> {
        let to = self.nodes.iter().find(|n| n.id == self.focus)?.at;
        if self.fresh { self.glide = to; self.fresh = false; }
        let k = 1. - (-dt * 26.).exp();
        let g = &mut self.glide;
        for (a, b) in [(&mut g.x, to.x), (&mut g.y, to.y), (&mut g.w, to.w), (&mut g.h, to.h)] { *a += (b - *a) * k; if (*a - b).abs() < 0.6 { *a = b; } }
        Some(self.glide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::r;
    fn press(f: impl Fn(&mut Press)) -> Press { let mut p = Press::default(); f(&mut p); p }
    fn lay(n: &mut Nav, all: &[(Id, R)], p: &Press) -> Option<Id> { n.begin(p); all.iter().filter(|a| n.item(a.0, a.1, None).go).map(|a| a.0).next() }

    #[test]
    fn a_column_and_a_grid_wrap() {
        let mut n = Nav::default();
        let all: Vec<(Id, R)> = (0..12).map(|i| (i, r((i % 4) as f32 * 30., (i / 4) as f32 * 30., 28., 28.))).collect();
        n.enter(0);
        for _ in 0..2 { lay(&mut n, &all, &Press::default()); }
        for (p, want) in [(press(|p| p.right = true), 1), (press(|p| p.down = true), 5), (press(|p| p.down = true), 9), (press(|p| p.down = true), 1), (press(|p| p.left = true), 0), (press(|p| p.left = true), 3), (press(|p| p.up = true), 11)] {
            lay(&mut n, &all, &p);
            assert_eq!(n.focus, want);
        }
    }
    /// The mouse lies where "Go down" was; the run ends, and something else is there now.
    #[test]
    fn a_pointer_lights_nothing_until_it_moves() {
        let all = [(1, r(0., 0., 20., 20.)), (2, r(0., 30., 20., 20.))];
        let lies = |x, y| Press { pointer: Some((x, y)), ..Default::default() };
        for first in [Press::default(), lies(5., 35.)] {
            let mut n = Nav::default();
            n.enter(1);
            lay(&mut n, &all, &first);
            for _ in 0..3 { lay(&mut n, &all, &lies(5., 35.)); assert_eq!(n.focus, 1); }
            lay(&mut n, &all, &lies(6., 35.));
            assert_eq!(n.focus, 2);
        }
    }
    #[test]
    fn a_click_needs_both_ends_on_the_same_control() {
        let mut n = Nav::default();
        let all = [(1, r(0., 0., 20., 20.)), (2, r(0., 30., 20., 20.))];
        n.enter(1);
        for _ in 0..2 { lay(&mut n, &all, &Press::default()); }
        let at = |x, y, down, up| Press { pointer: Some((x, y)), down_now: down, up_now: up, held: !up, ..Default::default() };
        assert_eq!(lay(&mut n, &all, &at(5., 35., true, false)), None);
        assert_eq!(n.focus, 2);
        assert_eq!(lay(&mut n, &all, &at(5., 5., false, true)), None);
        assert_eq!(lay(&mut n, &all, &at(5., 5., true, false)), None);
        assert_eq!(lay(&mut n, &all, &at(5., 5., false, true)), Some(1));
        assert_eq!(lay(&mut n, &all, &press(|p| p.accept = true)), Some(1));
    }
}

#[cfg(feature = "diagnostics")]
#[path = "nav_observation.rs"]
mod observation;
