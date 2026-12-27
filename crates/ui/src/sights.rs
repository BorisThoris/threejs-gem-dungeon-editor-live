//! What sits over the view itself: the crosshair, the way things lie from where you look, and what is coming for you.

use crate::draw::*;
use crate::hud::recovering;
use crate::icons::Icon;
use crate::sheet::Nine;
use crate::strip::strip;
use crate::ui::Ui;
use crate::*;
use std::f32::consts::{PI, TAU};

/// Which way something lies from where the player is looking: 0 ahead, clockwise, so a quarter turn is to the right.
pub fn bearing(ctx: &Ctx, w: &World, x: f32, y: f32) -> f32 { turn((y - w.player.y).atan2(x - w.player.x) - ctx.view.yaw) }
fn turn(a: f32) -> f32 { (a + PI).rem_euclid(TAU) - PI }
/// Part of a circle in whole pixels, `mid` clockwise from straight up.
pub(crate) fn arc(pen: &mut Pen, (cx, cy): (f32, f32), radius: f32, mid: f32, half: f32, dot: f32, c: Color) {
    let n = (half * 2. * radius / dot).ceil().max(1.) as i32;
    let mut last = (f32::MAX, 0.);
    for i in 0..=n {
        let a = mid - half + 2. * half * i as f32 / n as f32;
        let p = ((cx + a.sin() * radius - dot / 2.).round(), (cy - a.cos() * radius - dot / 2.).round());
        if p != last { pen.rect(r(p.0, p.1, dot, dot), c); last = p; }
    }
}
/// The teeth of `underfoot`, in pixels: how many, how far apart, how high, and how far over the strip, clear of the face.
/// From so many degrees on the sights of a single ball open.
const WIDE_SHOT: f32 = 3.;
const TEETH: f32 = 5.;
const GAP: f32 = 10.;
const TOOTH: f32 = 12.;
const OVER_FACE: f32 = 26.;
const DIAGONALS: [(f32, f32); 4] = [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)];

impl Ui {
    /// Something has you: the edge of the screen on its side breathes red. Behind you is the foot of it.
    pub(crate) fn hunted(&self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen) {
        let h = &self.hud;
        let foot = ctx.h - strip(ctx.w);
        if h.chase > 0.02 {
            let beat = if s.flashes { 0.62 + 0.24 * (h.clock * 6.4).sin() } else { 0.6 };
            let a = bearing(ctx, w, h.hunter.0, h.hunter.1);
            let red = |k: f32| fade([176, 22, 26, 255], h.chase * beat * (0.14 + 0.86 * k.max(0.)));
            let (sh, deep, wide) = (pen.sheet, (ctx.h * 0.15).round(), (ctx.w * 0.11).round());
            pen.cut_to(sh.fade_v, r(0., 0., ctx.w, deep), red(a.cos() * 0.6));
            pen.cut_to(sh.fade_v_back, r(0., foot - deep, ctx.w, deep), red(-a.cos()));
            pen.cut_to(sh.fade_h, r(0., 0., wide, foot), red(-a.sin()));
            pen.cut_to(sh.fade_h_back, r(ctx.w - wide, 0., wide, foot), red(a.sin()));
        }
        // A blow on its way from where nobody looks: a pale arc on its side, wider as it comes.
        for m in w.mobs.iter().filter(|m| m.mode == gem_core::Mode::Windup && w.looms(m)) {
            let k = (m.t / 0.25).min(1.);
            for (dot, c) in [(7., fade(INK, 0.55 * k)), (3., fade([255, 214, 120, 255], k))] { arc(pen, ((ctx.w / 2.).round(), (ctx.h / 2.).round()), 56., bearing(ctx, w, m.x, m.y), 0.15 + 0.35 * k, dot, c); }
        }
        // A blow: a red arc on the side it came from, or all round when it came from everywhere.
        if h.hurt < 1.1 {
            let k = 1. - smooth((h.hurt - 0.35) / 0.75);
            let c = ((ctx.w / 2.).round(), (ctx.h / 2.).round());
            let far = (h.hurt_at.0 - w.player.x).hypot(h.hurt_at.1 - w.player.y);
            let (mid, half) = if far < 0.05 { (0., PI) } else { (bearing(ctx, w, h.hurt_at.0, h.hurt_at.1), 0.5) };
            for (rad, dot, col) in [(44., 6., fade(INK, 0.4 * k)), (43., 2., fade([255, 74, 58, 255], k)), (45., 2., fade([214, 40, 38, 255], k))] { arc(pen, c, rad, mid, half, dot, col); }
        }
    }

    /// Teeth at the foot of the picture, over the face: something under your feet is about to go off, or has. They grow until then,
    /// so that it reads without colour, and stand for as long as you do.
    pub(crate) fn underfoot(&self, ctx: &Ctx, w: &World, pen: &mut Pen) {
        let Some(t) = w.trap_underfoot() else { return };
        let out = t.state == 2;
        let high = if out { TOOTH } else { (TOOTH * (0.35 + t.t)).min(TOOTH * 0.7).round() };
        let (mid, foot) = ((ctx.w / 2.).round(), (ctx.h - strip(ctx.w) - OVER_FACE).round());
        let wide = (TEETH * GAP) / 2.;
        pen.rect(r(mid - wide - 2., foot - 1., wide * 2. + 4., 4.), INK);
        pen.rect(r(mid - wide - 1., foot, wide * 2. + 2., 2.), if out { RED } else { ORANGE });
        for (grow, c) in [(1., INK), (0., if out { RED } else { ORANGE })] {
            for k in 0..TEETH as i32 {
                let x = mid - wide + GAP * (k as f32 + 0.5);
                for j in 0..high as i32 { let half = ((high - j as f32) * 0.3).ceil() + grow; pen.rect(r(x - half, foot - 1. - j as f32 - grow, half * 2., 1. + grow), c); }
            }
        }
    }

    /// The crosshair says what your hands could do: a dot for a blade, a fine cross for one ball, the true spread for
    /// seven or for one that is not held steady, brackets when Use would work, and a tick when a blow lands.
    pub(crate) fn sights(&self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen) {
        let (cx, cy) = ((ctx.w / 2.).round(), (ctx.h / 2.).round());
        let k = w.player.holds();
        let c = fade([255, 246, 226, 255], if pen.contrast { 1. } else { 0.88 });
        let mark = |pen: &mut Pen, b: R| { pen.rect(b.inset(-1.), INK); pen.rect(b, c); };
        let strays = w.shot_strays();
        mark(pen, r(cx - 1., cy - 1., 2., 2.));
        if k.balls > 0 && !w.player.supplied() {
            // Nothing to fire.
            pen.icon(Icon::Cross, cx - 3., cy + 6.);
        } else {
            let wide = k.balls > 1 || k.balls == 1 && strays > WIDE_SHOT;
            if k.balls == 1 && !wide { for (x, y, a, b) in [(-7., -1., 3., 2.), (4., -1., 3., 2.), (-1., -7., 2., 3.), (-1., 4., 2., 3.)] { mark(pen, r(cx + x, cy + y, a, b)); } }
            if wide {
                let half_high = (s.fov.clamp(50., 130.).to_radians() / 2.).tan() * 9. / 16.;
                let rad = (strays.to_radians().tan() / half_high * ctx.h / 2.).round();
                for a in [-PI / 2., PI / 2.] { arc(pen, (cx, cy), rad, a, 0.42, 3., fade(INK, 0.4)); arc(pen, (cx, cy), rad, a, 0.42, 1., c); }
            }
        }
        if w.player.act == gem_core::Act::Charge {
            let fill = (w.player.act_t / w.player.charge_time()).clamp(0., 1.);
            pen.rect(r(cx - 11., cy + 10., 22., 3.), INK);
            pen.rect(r(cx - 10., cy + 11., (20. * fill).round(), 1.), if fill >= 1. { GOLD } else { c });
        }
        let counter = w.player.arms.counter - w.time;
        if counter > 0. && w.player.act == gem_core::Act::Idle && w.player.can_parry() {
            let fade_by = (counter / 0.15).min(1.);
            let points = [(cx - 9., 1.), (cx + 9., -1.)].into_iter()
                .flat_map(|(x, dir)| (0..3).map(move |d| r(x + dir * d as f32, cy + 6. + d as f32, 1., 1.)));
            for p in points.clone() { pen.rect(p.inset(-1.), fade(INK, fade_by)); }
            for p in points { pen.rect(p, fade(GOLD, fade_by)); }
        }
        // The brackets step aside while a blow is being marked.
        let landed = self.hud.kill < 0.3 || self.hud.hit < 0.18 || s.marks && self.marks.stopped();
        if !landed && w.prompt.as_ref().is_some_and(|p| p.ok) {
            for (sx, sy) in DIAGONALS {
                let (x, y) = (if sx > 0. { cx + 10. } else { cx - 11. }, if sy > 0. { cy + 10. } else { cy - 11. });
                let bars = [r(if sx < 0. { x } else { x - 3. }, y, 4., 1.), r(x, if sy < 0. { y } else { y - 3. }, 1., 4.)];
                for b in bars { pen.rect(b.inset(-1.), fade(INK, 0.6)); }
                for b in bars { pen.rect(b, GOLD); }
            }
        }
        let h = &self.hud;
        if s.marks { self.marks.draw(pen, cx, cy); }
        // Not over what is said at the top of a low screen.
        if s.marks && h.low < cy - 36. { self.knowhow.draw(pen, cx, cy, ctx.w - 24., !self.marks.busy()); }
        let (age, reach, tc) = if h.kill < 0.3 { (h.kill / 0.3, 9, GOLD) } else { (h.hit / 0.18, 6, WHITE) };
        // What armour stopped is told by the bars instead.
        if age < 1. && (h.kill < 0.3 || !(s.marks && self.marks.stopped())) {
            for i in 4..4 + reach { for (sx, sy) in DIAGONALS {
                let (x, y) = (if sx < 0. { cx - i as f32 - 1. } else { cx + i as f32 }, if sy < 0. { cy - i as f32 - 1. } else { cy + i as f32 });
                pen.rect(r(x - 1., y, 3., 1.), fade(INK, 0.6 * (1. - age)));
                pen.rect(r(x, y, 1., 1.), fade(tc, 1.4 * (1. - age)));
            } }
        }
        // Each arm fills back up on its own side: the kick on the left, the weapon on the right.
        for (kick, x) in [(true, -20.), (false, 18.)] {
            let left = recovering(w, kick);
            if left <= 0. { continue; }
            pen.rect(r(cx + x - 1., cy - 8., 4., 16.), fade(INK, 0.7));
            let up = ((1. - left) * 14.).round();
            pen.rect(r(cx + x, cy + 7. - up, 2., up), if kick { TEXT } else { GOLD });
        }
    }

    /// A ribbon of headings under the top edge, with the stair and your own marks on it once you know where they are.
    pub(crate) fn compass(&self, ctx: &Ctx, w: &World, pen: &mut Pen, at: R) {
        pen.nine(Nine::Tag, at, fade(WHITE, 0.8));
        let from = pen.out.len();
        let (mid, half, see) = (at.mid().0, at.w / 2. - 6., 1.15f32);
        let place = |a: f32| (a.abs() < see).then(|| (mid + a / see * half).round());
        for i in 0..24 {
            let a = turn(i as f32 * PI / 12. - ctx.view.yaw);
            let Some(x) = place(a) else { continue };
            let k = ((see - a.abs()) / 0.25).clamp(0., 1.);
            // East is 0, and south a quarter turn on.
            if i % 6 == 0 {
                let l = ["E", "S", "W", "N"][i / 6];
                pen.text(x - 2., at.y + 3., l, fade(if l == "N" { GOLD } else { TEXT }, k), On::Shade);
            } else {
                let tall: f32 = if i % 3 == 0 { 5. } else { 3. };
                pen.rect(r(x, at.y + ((13. - tall) / 2.).floor(), 1., tall), fade(DIM, k * 0.8));
            }
        }
        self.matter.loosen(pen, from, self.pulled_to(ctx, w), 1.);
        pen.rect(r(mid, at.bottom() - 2., 1., 3.), PALE);
        let lamp = w.lamp_for_signs().map(|t| (t.x, t.y));
        let tow = w.tow_survey_mark();
        self.map_signs(w, |g| {
            let follows = match g.icon {
                Icon::MLamp => lamp == Some((g.x, g.y)),
                Icon::MShore => tow == Some((g.x, g.y)),
                Icon::MStairs | Icon::MCave | Icon::MCellar | Icon::MMark | Icon::MBell | Icon::MLookout | Icon::Star | Icon::Hammer => true,
                _ => false,
            };
            if !follows || (g.x - w.player.x).hypot(g.y - w.player.y) < 1.5 { return; }
            if let Some(x) = place(bearing(ctx, w, g.x, g.y)) { let (iw, _) = pen.icon_size(g.icon); pen.icon(g.icon, x - (iw / 2.).floor(), at.bottom()); }
        });
    }
}
