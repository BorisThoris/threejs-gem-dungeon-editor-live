//! The full-screen moments: going down a floor, the choice at the last stair, and how it ended.

use crate::art::tick;
use crate::draw::*;
use crate::hud::bind_glyph;
use crate::icons::Icon;
use crate::menus::{NIGHT, clock, plural};
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::{FOOT, Ui};
use crate::*;
use gem_core::tuning::FLOORS;
use gem_core::Phase;

impl Ui {
    pub(crate) fn floor_card(&mut self, ctx: &Ctx, s: &Settings, pen: &mut Pen) {
        let Some(w) = ctx.world else { return };
        pen.rect(r(0., 0., ctx.w, ctx.h), INK);
        // Down a stair in the dark, and out of it onto the landing: what floor this is, its own door says.
        if w.landing.on { return; }
        let (name, line) = w.place();
        let (cx, cy) = ((ctx.w / 2.).round(), (ctx.h * 0.44).round());
        let glow = pen.sheet.glow;
        pen.cut_to(glow, r(cx - 190., cy - 70., 380., 150.), fade([190, 90, 40, 255], 0.16 * self.come(0)));
        // Four beats: which floor, its name, its warning, and what you bring to it.
        let beat = |i: usize| self.fade_in((self.t - 0.06 - i as f32 * 0.12) / 0.3);
        let count = if w.is_above() { "Above ground".to_string() } else if w.depth > FLOORS { "Below the last stair".to_string() } else { format!("Floor {} of {FLOORS}", w.depth) };
        let count = if w.cycle > 0 { format!("{count}, round {}", w.cycle + 1) } else { count };
        pen.alpha = beat(0);
        pen.line(r(0., cy - 38., ctx.w, 9.), Al::Mid, &count, DIM, On::Bare);
        pen.alpha = beat(1);
        pen.title(r(4., cy - 22. + ((1. - beat(1)) * 4.).round(), ctx.w - 8., 16.), Al::Mid, name, GOLD);
        let rw = (220. * beat(1)).round();
        pen.rule((cx - rw / 2.).round(), cy + 3., rw);
        pen.alpha = beat(2);
        let lw = (ctx.w - 32.).min(290.);
        let h = pen.para(r((cx - lw / 2.).round(), cy + 14., lw, 44.), Al::Mid, line, TEXT, On::Bare);
        pen.alpha = beat(3);
        let p = &w.player;
        let y = cy + 30. + h;
        let mut parts: Vec<(Icon, String)> = vec![(Icon::Heart, format!("{}", p.lives)), (Icon::Gem, format!("{}", p.gems))];
        if p.kits > 0 { parts.push((Icon::Kit, format!("{}", p.kits))); }
        let tw: f32 = parts.iter().map(|(i, s)| pen.icon_size(*i).0 + 4. + pen.width(s)).sum::<f32>() + 14. * (parts.len() - 1) as f32;
        let mut x = (cx - tw / 2.).round();
        for (i, s) in &parts { let (iw, ih) = pen.icon_size(*i); pen.icon(*i, x, y + ((8. - ih) / 2.).round()); x += iw + 4.; x += pen.text(x, y, s, TEXT, On::Bare) + 14.; }
        if w.toll > 0 { pen.line(r(0., y + 16., ctx.w, 9.), Al::Mid, &if p.owed > 0 { format!("The door here asks {}, and {} of that is owed from above.", w.toll, p.owed) } else { format!("The door here asks {} gems.", w.toll) }, ORANGE, On::Bare); }
        pen.alpha = if w.phase_t > 0.8 { ease((w.phase_t - 0.8) / 0.3) * 0.9 } else { 0. };
        let hint = if ctx.device == Device::Touch { "Tap to go on" } else { "Go on" };
        let g = bind_glyph(pen, ctx, s, Bind::Use, 0., 0., false);
        let hx = (cx - (g + 5. + pen.width(hint)) / 2.).round();
        bind_glyph(pen, ctx, s, Bind::Use, hx, ctx.h - 24., true);
        pen.text(hx + g + 5., ctx.h - 21., hint, DIM, On::Bare);
        pen.alpha = 1.;
    }

    pub(crate) fn crossroads(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        pen.night(ctx.w, ctx.h);
        let tall = ctx.w < 460.;
        let mut room = r(8., 8., ctx.w - 16., ctx.h - FOOT - 12.);
        pen.title(room.top(18.), Al::Mid, "The last stair", GOLD);
        pen.rule((ctx.w / 2. - 110.).round(), room.y + 1., 220.);
        room.top(9.);
        let line = "The toll is paid. Three ways on from here.";
        pen.line(room.top(15.), Al::Mid, line, DIM, On::Shade);
        let gems = plural(w.player.gems, "gem", "gems");
        let again = w.cycle + 1;
        let cards: [(&str, String, String, Action); 3] = [
            ("Climb out", format!("Leave now with {gems}."), "The run ends, and it counts as an escape.".into(), Action::ClimbOut),
            ("The Crown", "Face the Crown Warden. There is no stair back.".into(), format!("Put it down and you leave with {} more gems. Fall and you leave with nothing.", gem_core::tuning::BOSS_REWARD), Action::FaceCrown),
            ("Go round again", "Three fresh floors. You keep your lives, gems, weapons, relics and satchel.".into(), format!("Everything down there doubles in strength and health, to {}× what it was at first.", 1u64 << again.min(20)), Action::ContinueCycle),
        ];
        let gap = 6.;
        let (cw, ch) = if tall { (room.w, ((room.h - gap * 2.) / 3.).floor().min(132.)) } else { (((room.w - gap * 2.) / 3.).floor().min(190.), (room.h - 4.).min(236.)) };
        let x0 = room.x + if tall { 0. } else { ((room.w - cw * 3. - gap * 2.) / 2.).floor() };
        let y0 = room.y + ((room.h - if tall { ch * 3. + gap * 2. } else { ch }) / 2.).floor().max(0.);
        // All three pictures stand on one line, so the names do too.
        let col = cw - 18. - if tall { 104. } else { 0. };
        let body = cards.iter().map(|c| pen.height(&c.1, col) + pen.height(&c.2, col)).fold(0., f32::max) + 30.;
        for (i, (name, does, cost, act)) in cards.into_iter().enumerate() {
            let at = if tall { r(x0, y0 + i as f32 * (ch + gap), cw, ch) } else { r(x0 + i as f32 * (cw + gap), y0, cw, ch) };
            let hit = self.nav.item(i as Id, at, None);
            let k = self.come(i * 2);
            pen.alpha = k;
            pen.dy = ((1. - k) * 8.).round();
            pen.nine(Nine::Slot, at, WHITE);
            let mut b = at.pad(9., 8.);
            let stage = if tall { b.left(96.) } else { b.top((b.h - body).clamp(44., 110.)) };
            if tall { b.left(8.); }
            let (fx, fy) = (stage.mid().0.round(), if tall { stage.bottom() - 14. } else { stage.bottom() - 8. });
            let tint = if hit.on { WHITE } else { [130, 122, 138, 255] };
            let glow = pen.sheet.glow;
            pen.clip = Some(if tall { at.inset(2.) } else { stage }.moved(0., pen.dy));
            pen.cut_to(glow, r(fx - 60., fy - 70., 120., 96.), fade([[255, 220, 160, 255], [230, 50, 30, 255], [255, 140, 50, 255]][i], if hit.on { 0.4 } else { 0.16 }));
            let t = if hit.on { ctx.time } else { 0. };
            match i {
                0 => pen.sprite(tick(&self.art.front[w.delver as usize], t, 5.), fx, fy, tint),
                1 => pen.sprite(tick(&self.art.crown, t, 5.), fx, fy, tint),
                _ => { pen.sprite(self.art.stairs, fx, fy - 2., tint); pen.sprite(tick(&self.art.back[w.delver as usize], t, 5.), fx, fy + 5., tint); }
            }
            pen.clip = None;
            pen.title(b.top(24.), if tall { Al::Left } else { Al::Mid }, name, if hit.on { [255, 214, 120, 255] } else { [176, 160, 140, 255] });
            let al = if tall { Al::Left } else { Al::Mid };
            let h = pen.height(&does, b.w);
            pen.para(b.top(h + 4.), al, &does, TEXT, On::Shade);
            pen.para(b, al, &cost, if hit.on { ORANGE } else { DIM }, On::Shade);
            pen.dy = 0.;
            pen.alpha = 1.;
            if self.accept(hit, true) { acts.push(act); }
        }
        self.glow_frame(pen, ctx.dt);
        self.footer(ctx, pen, "Choose", "");
    }

    pub(crate) fn ending(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        // The deeds are listed below, and nothing may hide what ended the run.
        self.toasts.clear();
        let won = w.phase == Phase::Won;
        let p = &w.player;
        pen.rect(r(0., 0., ctx.w, ctx.h), fade(NIGHT, self.fade_in(self.t / 0.5)));
        let tall = ctx.w < 460.;
        let mut room = r(8., 8., ctx.w - 16., ctx.h - FOOT - 12.);
        let head = if !won && w.is_above() { "You go no further" } else if !won { "You stay down there" } else if w.depth > FLOORS { "Uncrowned" } else { "Out" };
        let beat = |i: usize| self.fade_in((self.t - i as f32 * 0.09) / 0.28);
        pen.alpha = beat(0);
        pen.title(room.top(18.), Al::Mid, head, if won { GOLD } else { RED });
        pen.rule((ctx.w / 2. - 110.).round(), room.y + 1., 220.);
        room.top(9.);
        let how = if won { if p.gems == 0 { "With nothing to show for it but the air.".to_string() } else { format!("You climb into the light with {}.", plural(p.gems, "gem", "gems")) } }
            else { reckoning::cause(w) };
        let wide = room.w.min(470.);
        let at = room.top(pen.height(&how, wide).max(LINE) + 4.);
        pen.para(at.center(wide, at.h), Al::Mid, &how, TEXT, On::Shade);
        // What might have saved you, where it cannot be missed.
        if !won { for h in &w.fate.help {
            let s = reckoning::advice(*h);
            let at = room.top(pen.height(&s, wide) + 2.);
            pen.para(at.center(wide, at.h), Al::Mid, &s, TEAL, On::Shade);
        } }
        room.top(6.);

        // Buttons first in the reckoning, so the rest gets what is left.
        let mut labels: Vec<(&str, Action)> = vec![];
        if won {
            labels.push(("Courtyard", Action::ToLocker));
            labels.push(("Go round again", Action::ContinueCycle));
        }
        // With friends another run is one for all who are here.
        labels.push((if crate::SHOP && self.friends.mates.len() > 1 { "Again together" } else { "New run" }, Action::Start { delver: w.delver, seed: None }));
        labels.push(("Same seed", Action::Start { delver: w.delver, seed: Some(w.seed) }));
        labels.push(("Title", Action::Quit));
        let n = labels.len();
        let bh = self.thumb(ctx, 19.);
        let foot = room.foot(if tall { n as f32 * (bh + 4.) } else { bh + 5. });
        let note = room.foot(if won { 14. } else { 2. });

        let body = room.center(if tall { room.w } else { room.w.min(470.) }, room.h);
        let (mut pic, mut list) = if tall { let mut b = body; let t = b.top(74.); (t, b) } else { let mut b = body; let l = b.left(130.); b.left(12.); (l, b) };
        pen.alpha = beat(1);
        pic.h -= 6.;
        let (fx, fy) = (pic.mid().0.round(), (pic.y + pic.h * if tall { 0.86 } else { 0.4 }).round());
        let glow = pen.sheet.glow;
        pen.cut_to(glow, r(fx - 64., fy - 62., 128., 88.), if won { [255, 214, 140, 96] } else { [170, 30, 26, 70] });
        pen.cut_to(glow, r(fx - 20., fy - 6., 40., 12.), if won { [255, 214, 140, 110] } else { [90, 10, 14, 200] });
        let d = w.delver as usize;
        let (who, tint) = if won { (tick(&self.art.front[d], ctx.time, 5.), WHITE) } else { (self.art.fallen[d], [200, 176, 180, 255]) };
        if tall { pen.sprite(who, fx, fy, tint); } else { pen.sprite2(who, fx, fy, tint); }
        if !tall {
            pen.line(r(pic.x, fy + 14., pic.w, 9.), Al::Mid, w.delver.info().name, DIM, On::Shade);
            pen.icon(Icon::Gem, fx - 14., fy + 29.);
            pen.title(r(fx, fy + 26., 50., 14.), Al::Left, &p.gems.to_string(), PALE);
        }
        pen.alpha = 1.;

        let b = &self.before;
        let s = &w.stats;
        let best = won && p.gems > b.best_haul;
        let place = if w.is_above() { "above ground".to_string() } else if w.depth > FLOORS { "the Crown Chamber".to_string() } else { format!("{} of {FLOORS}", w.depth) };
        let place = if w.cycle > 0 { format!("{place}, round {}", w.cycle + 1) } else { place };
        let deep = w.depth > b.deepest;
        let fast = won && w.cycle == 0 && (b.fastest == 0. || s.seconds < b.fastest);
        let rows = [
            ("Haul", if won { plural(p.gems, "gem", "gems") } else { format!("{}, left behind", plural(p.gems, "gem", "gems")) }, best), ("Floor", place, deep), ("Time", clock(s.seconds), fast),
            ("Put down", plural(s.kills, "thing", "things"), false), ("Lives lost", s.lives_lost.to_string(), false), ("Tried", reckoning::tried(w), false), ("Seed", w.seed.to_string(), false),
        ];
        let news = w.deeds.iter().filter(|d| !b.deeds.contains(d)).count();
        let two = list.w > 250.;
        let named = if news > 0 { 18. + news.div_ceil(if two { 2 } else { 1 }) as f32 * 13. } else { 0. };
        // The lives before this one are told where there is room for that beside the rest.
        let tale = reckoning::before(w);
        let tale_h = pen.height(&tale, list.w) + 6.;
        let told = !tale.is_empty() && list.h >= rows.len() as f32 * 12. + named + tale_h;
        let step = ((list.h - if told { named + tale_h } else if news > 0 { 30. } else { 4. }) / rows.len() as f32).clamp(11., 15.).floor();
        for (i, (a, v, new)) in rows.iter().enumerate() {
            let at = list.top(step);
            pen.alpha = beat(i + 2);
            if i % 2 == 0 { pen.rect(at, [255, 255, 255, 9]); }
            let mut end = at.pad(6., 0.);
            if *new { let nw = pen.width("best yet") + 11.; let e = r(end.right() - nw, at.y, nw, at.h); pen.icon(Icon::Star, e.x, at.y + (at.h / 2.).floor() - 4.); pen.line(r(e.x + 11., e.y, nw - 11., e.h), Al::Left, "best yet", GOLD, On::Shade); end.w -= nw + 6.; }
            pen.line(r(end.x, end.y, 66., end.h), Al::Left, a, DIM, On::Shade);
            pen.line(r(end.x + 66., end.y, end.w - 66., end.h), Al::Right, v, TEXT, On::Shade);
        }
        if told {
            let at = list.top(tale_h);
            pen.alpha = beat(8);
            pen.para(at.pad(6., 4.), Al::Left, &tale, DIM, On::Shade);
        }
        if news > 0 {
            list.top(6.);
            pen.alpha = beat(8);
            pen.line(list.top(12.), Al::Left, if news == 1 { "A new deed" } else { "New deeds" }, GOLD, On::Shade);
            // As many as fit by name, and a count of the rest.
            let (cols, cw) = if two { (2, (list.w / 2.).floor()) } else { (1, list.w) };
            let room = ((list.h / 13.).floor() as usize).max(1) * cols;
            let show = if news > room { room - 1 } else { news };
            for (i, d) in w.deeds.iter().filter(|d| !b.deeds.contains(d)).take(show).enumerate() {
                let c = r(list.x + (i % cols) as f32 * cw, list.y + (i / cols) as f32 * 13., cw - 4., 11.);
                pen.icon(Icon::Star, c.x + 1., c.y + 2.);
                pen.line(r(c.x + 13., c.y, c.w - 13., 11.), Al::Left, d.info().0, TEXT, On::Shade);
            }
            if show < news { let i = show; pen.line(r(list.x + (i % cols) as f32 * cw + 13., list.y + (i / cols) as f32 * 13., cw - 17., 11.), Al::Left, &format!("and {} more", news - show), DIM, On::Shade); }
        }
        pen.alpha = beat(3);
        if won { pen.line(note, Al::Mid, "Going round again keeps all you carry, and doubles what is down there.", DIM, On::Shade); }
        let bw = if tall { foot.w.min(200.) } else { ((foot.w - 6. * (n - 1) as f32) / n as f32).floor().min(116.) };
        let x0 = (foot.x + (foot.w - if tall { bw } else { bw * n as f32 + 6. * (n - 1) as f32 }) / 2.).round();
        for (i, (label, act)) in labels.into_iter().enumerate() {
            let at = if tall { r(x0, foot.y + 2. + i as f32 * (bh + 4.), bw, bh) } else { r(x0 + i as f32 * (bw + 6.), foot.y + 3., bw, bh) };
            if self.button(pen, i as Id, at, label, true) { acts.push(act); }
        }
        pen.alpha = 1.;
        self.footer(ctx, pen, "Choose", "");
    }
}
