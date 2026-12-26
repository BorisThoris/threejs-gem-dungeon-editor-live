//! Everything behind the pause: the satchel, the naming table, the full map, and giving up.

use crate::chart::{self, Style};
use crate::draw::*;
use crate::hud::{bind_glyph, mark};
use crate::icons::Icon;
use crate::menus::{clock, plural};
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::{FOOT, Screen, Ui};
use crate::*;
use gem_core::{Charge, Family, Pair, Relic};

#[derive(Default)]
pub struct Satchel {
    /// Kinds the player has carried this run, so only things they have seen can be named.
    met: [bool; 13], seed: u32,
    /// The slot whose choices are open, and the slot being carried somewhere else.
    pick: Option<usize>, moving: Option<usize>, dragged: bool,
    guess: [Option<Item>; 13],
}
impl Satchel {
    pub fn watch(&mut self, w: &World) {
        if self.seed != w.seed && w.cycle == 0 { *self = Satchel { seed: w.seed, ..Satchel::default() }; }
        for &i in &w.player.items { self.met[i as usize] = true; }
    }
    pub fn rest(&mut self) { (self.pick, self.moving, self.dragged) = (None, None, false); self.guess = [None; 13]; }
}

const ARMS: Id = 30;
const PAIRS: Id = 40;
const DO: Id = 60;
const NAME: Id = 70;

/// "a cursed cloudy potion" reads oddly as a heading.
pub fn heading(s: &str) -> String {
    let s = s.strip_prefix("an ").or_else(|| s.strip_prefix("a ")).unwrap_or(s);
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

impl Ui {
    pub(crate) fn pause(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        self.scrim(ctx, pen, 0.62);
        const ALL: [&str; 6] = ["Resume", "Satchel", "Map", "Handbook", "Options", "Abandon the run"];
        // Nobody abandons a run that others play as well: they leave it, on the page that says who is there.
        let together = !self.friends.mates.is_empty();
        let touch = ctx.device == Device::Touch;
        let step = if touch { self.thumb(ctx, 0.) + 3. } else { ((ctx.h - 125.) / ALL.len() as f32).clamp(18., 22.).floor() };
        // Two and two where a column of them is too tall for fingers.
        let cols = if touch && ALL.len() as f32 * step + 66. > ctx.h - FOOT - 6. { 2 } else { 1 };
        let mut room = self.window(ctx, pen, if cols > 1 { 320. } else { 220. }, ALL.len().div_ceil(cols) as f32 * step + 66., if together { "Together" } else { "Paused" });
        let place = w.place().0;
        pen.line(room.top(11.), Al::Mid, place, TEXT, On::Shade);
        pen.line(room.top(14.), Al::Mid, &format!("{}, seed {}", clock(w.stats.seconds), w.seed), DIM, On::Shade);
        room.top(3.);
        for (i, name) in ALL.iter().enumerate() {
            let name = if i == 5 && self.practice { "Return to run" } else if i == 5 && together { "Friends" } else { *name };
            let all = room.pad(14., 0.);
            let w = ((all.w - (cols - 1) as f32 * 8.) / cols as f32).floor();
            if !self.button(pen, i as Id, r(all.x + (i % cols) as f32 * (w + 8.), all.y + (i / cols) as f32 * step, w, step - 3.), name, true) { continue; }
            match i { 0 => acts.push(Action::Pause(false)), 1 => self.open(Screen::Satchel), 2 => self.open(Screen::Chart), 3 => self.open(Screen::Handbook), 4 => self.open(Screen::Options), _ if self.practice => acts.push(Action::Practice), _ => self.open(if together { Screen::Friends } else { Screen::Abandon }) }
        }
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Resume") || (ctx.press.pause && self.t > ctx.dt) { self.nav.sounds.push(2); acts.push(Action::Pause(false)); }
    }

    pub(crate) fn abandon(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        self.scrim(ctx, pen, 0.62);
        let bh = self.thumb(ctx, 19.);
        let mut room = self.window(ctx, pen, 250., 109. + bh, "Abandon the run?");
        let gems = ctx.world.map_or(0, |w| w.player.gems);
        let line = if gems > 0 { format!("{} go back into the dark with you. Nothing is kept but the record of it.", plural(gems, "gem", "gems")) } else { "Nothing is kept but the record of it.".into() };
        pen.para(room.top(36.), Al::Mid, &line, TEXT, On::Shade);
        let b = room.foot(bh + 1.);
        let half = ((b.w - 10.) / 2.).floor();
        if self.button(pen, 0, r(b.x, b.y, half, bh), "Keep going", true) { self.close(); }
        else if self.button(pen, 1, r(b.x + half + 10., b.y, half, bh), "Abandon", true) { acts.push(Action::Quit); }
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", "Back") && self.top() == Screen::Abandon { self.close(); }
    }

    // ------------------------------------------------------------ the satchel
    pub(crate) fn satchel(&mut self, ctx: &Ctx, s: &Settings, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        let p = &w.player;
        self.scrim(ctx, pen, 0.62);
        let tall = ctx.w < 460.;
        let mut room = self.window(ctx, pen, 590., if tall { 540. } else { 316. }, "Satchel");
        let tile = self.thumb(ctx, if ctx.h < 300. { 25. } else { 28. });
        let bh = self.thumb(ctx, 18.);
        let gw = tile * 4. + 6.;
        let (mut left, mut mid, arms) = if tall {
            let mut up = room.top((room.h * 0.46).round());
            let l = up.left(gw);
            up.left(10.);
            (l, up, room)
        } else {
            let l = room.left(gw);
            room.left(10.);
            let a = room.foot_right(((room.w - 10.) * 0.52).round());
            (l, r(room.x, room.y, room.w - 10., room.h), a)
        };

        // The bag: the belt first, because those four are the ones a hand can find in the dark.
        pen.line(left.top(11.), Al::Left, "Belt", GOLD, On::Shade);
        let count = format!("{} of {}", p.items.len(), p.slots);
        pen.line(r(left.x, left.y - 11., left.w, 11.), Al::Right, &count, if p.items.len() >= p.slots { ORANGE } else { DIM }, On::Shade);
        let top = left.y + 1.;
        let place = |i: usize| r(left.x + (i % 4) as f32 * (tile + 2.), top + (i / 4) as f32 * (tile + 2.) + if i > 3 { 6. } else { 0. }, tile, tile);
        if self.satchel.pick.is_some_and(|i| p.at(i).is_none()) { self.satchel.rest(); }
        let mut looked = self.satchel.pick;
        let mut dropped = None;
        for i in 0..p.places().min(16) {
            let at = place(i);
            let hit = self.nav.item(i as Id, at, None);
            pen.nine(if i < 4 { Nine::Belt } else { Nine::Slot }, at, WHITE);
            let Some(item) = p.at(i) else {
                if self.satchel.dragged { if ctx.press.up_now && ctx.press.pointer.is_some_and(|q| at.has(q)) { dropped = Some(i); } }
                else if hit.go { if self.satchel.moving.is_some() { dropped = Some(i); } else { self.nav.sounds.push(3); } }
                continue;
            };
            let lifted = self.satchel.moving == Some(i);
            pen.sprite_mid(self.art.item(item, &w.lore), at, if lifted { [255, 255, 255, 80] } else { WHITE });
            mark(pen, w.lore.charge[item as usize], at.right() - 9., at.bottom() - 9.);
            if !w.knows(item) { pen.icon(Icon::Question, at.right() - 7., at.y + 3.); }
            if hit.on && looked.is_none() { looked = Some(i); }
            // Dragging: down on one, out, and up on another.
            if hit.held && let Some(q) = ctx.press.pointer && (q.0 - self.nav.from.0).hypot(q.1 - self.nav.from.1) > 5. && self.satchel.moving.is_none() { self.satchel.moving = Some(i); self.satchel.dragged = true; self.satchel.pick = None; }
            if self.satchel.dragged && ctx.press.up_now && let Some(q) = ctx.press.pointer && at.has(q) { dropped = Some(i); }
            if !hit.go || self.satchel.dragged { continue; }
            match self.satchel.moving.take() {
                Some(from) => { self.satchel.moving = Some(from); dropped = Some(i); }
                None => { self.nav.sounds.push(1); self.satchel.pick = Some(i); self.nav.focus = DO; self.nav.pointing = false; }
            }
        }
        if let Some(to) = dropped && let Some(from) = self.satchel.moving {
            if from != to { acts.push(Action::Swap(from, to)); self.nav.sounds.push(1); }
            self.satchel.rest();
        }
        if self.satchel.dragged && !ctx.press.held { self.satchel.rest(); }
        // The rest of what is carried, under the grid.
        let rows = p.places().div_ceil(4).min(4) as f32;
        let mut y = top + rows * (tile + 2.) + 11.;
        for (icon, line) in [(Icon::Gem, if w.toll > 0 { format!("{} of {} for the door", p.gems, w.toll) } else { plural(p.gems, "gem", "gems") }), (Icon::Key, if p.keys > 0 { plural(p.keys, "iron key", "iron keys") } else { "No key".into() }), (Icon::Kit, if p.kits > 0 { format!("Planks for {}", plural(p.kits, "door", "doors")) } else { "No planks".into() })] {
            if y + 9. > left.bottom() - bh - 3. { break; }
            let (iw, ih) = pen.icon_size(icon);
            pen.icon(icon, left.x + ((11. - iw) / 2.).floor(), y + ((8. - ih) / 2.).floor());
            pen.line(r(left.x + 16., y, left.w - 16., 8.), Al::Left, &line, DIM, On::Shade);
            y += 13.;
        }
        if y + 9. <= left.bottom() - bh - 3. {
            pen.icon(Icon::Drop, left.x + 2., y);
            pen.line(r(left.x + 16., y, left.w - 16., 8.), Al::Left, &format!("{:.0} ether", p.ether.floor()), DIM, On::Shade);
            y += 13.;
        }
        // What has been gathered: the sign of each, over a tube marked off in edges where there is room for that.
        if y + 8. <= left.bottom() - bh - 3. {
            let holds = gem_core::tuning::craft::STORE_HOLDS as f32;
            for (i, (stuff, n)) in p.craft.store.all().enumerate() {
                let x = left.x + 2. + i as f32 * 22.;
                pen.icon(crate::forge::sign(stuff), x + 6., y);
                if y + 15. > left.bottom() - bh - 3. { continue; }
                let (at, c) = (r(x, y + 9., 20., 6.), gem_core::craft::edge_rgb(stuff));
                pen.rect(at, INK);
                pen.rect(r(at.x + 1., at.y + 1., (18. * n as f32 / holds).ceil(), 4.), [c[0], c[1], c[2], 255]);
                for k in 1..3 { pen.rect(r(at.x + 1. + k as f32 * 6., at.y + 1., 1., 2.), INK); }
            }
        }
        let unknown = Item::ALL.iter().filter(|i| self.satchel.met[**i as usize] && !w.knows(**i)).count();
        let b = left.foot(bh + 1.);
        if self.button(pen, NAME, r(b.x, b.y + 1., b.w, bh), &format!("Name them ({unknown})"), unknown >= 3) { self.open(Screen::Naming); self.end_window(pen); return; }

        // Arms on top, relics under, on the right.
        let mut arms = arms;
        let mut seen: Option<(&'static str, String, String, Color)> = None;
        let mut shown = None;
        let row = arms.top(bh + 3.);
        let label = if p.loot.offer.is_some() { "Compare finds" } else if w.outfitter() { "Outfits and runes" } else { "Arms and runes" };
        if self.button(pen, 29, r(row.x, row.y, row.w, bh), label, self.satchel.moving.is_none()) {
            self.open(Screen::Armory);
            if w.bite_pending() { self.selected = 7; } else if p.loot.offer.is_some() { self.selected = 108; } else if w.outfitter() { self.selected = 20; }
            self.nav.focus = self.selected;
            self.end_window(pen);
            return;
        }
        // The rest are on the full rack with their fittings.
        let rack = if p.weapons.len() > 3 { if ctx.h < 300. { 17. } else { 20. } } else { 24. };
        // For a finger as tall as leaves room for the relics.
        let rack = if ctx.device == Device::Touch { ((arms.h - 87.) / p.weapons.len().clamp(1, 6) as f32).floor().clamp(rack, rack.max(self.thumb(ctx, 0.) + 2.)) } else { rack };
        let slots = (((arms.h - 87.) / rack).floor() as usize).clamp(1, 6);
        let from = p.weapons.iter().position(|a| *a == p.weapon).unwrap_or(0).saturating_sub(slots - 1);
        for (i, &a) in p.weapons.iter().skip(from).take(slots).enumerate() {
            let at = arms.top(rack);
            let at = r(at.x, at.y, at.w, rack - 2.);
            use gem_core::wield::Hand;
            let grip = r(at.right() - 31., at.y, 31., at.h);
            let hit = self.nav.item(ARMS + i as Id, r(at.x, at.y, at.w - grip.w, at.h), None);
            let left = self.button(pen, ARMS + 60 + i as Id, grip, "L", true);
            let held = p.weapon_in(Hand::Right) == Some(a);
            let held_left = p.weapon_in(Hand::Left) == Some(a);
            let k = p.gear.info(a);
            pen.nine(Nine::Slot, r(at.x, at.y, at.w - grip.w, at.h), WHITE);
            let made = p.loot.get(a);
            let tint = crate::armory::tint(made, if held { WHITE } else { [170, 162, 174, 255] });
            pen.whole(self.art.held(&p.gear, a), r(at.x + 2., at.y + 1., 34., at.h - 2.), tint);
            if let Some(m) = made {
                for j in 0..m.tier() { pen.rect(r(at.x + 4. + j as f32 * 5., at.bottom() - 3., 4., 1.), GOLD); }
            }
            // A long name in a narrow rack leaves room for the tick, and not for the words after it.
            let name = made.map(|m| m.name(a));
            let title = name.as_deref().filter(|s| pen.width(s) <= at.w - 52. - grip.w).unwrap_or(k.name);
            let wide = pen.width(title) <= at.w - 87. - grip.w;
            let at = r(at.x, at.y, at.w - grip.w, at.h);
            pen.line(r(at.x + 38., at.y, at.w - if wide { 87. } else { 52. }, at.h), Al::Left, title, if held { PALE } else { TEXT }, On::Shade);
            if held { pen.icon(Icon::Check, at.right() - if wide { 47. } else { 11. }, at.y + ((at.h - 7.) / 2.).floor()); }
            pen.line(r(at.right() - 50., at.y, 45., at.h), Al::Right, if held && wide { "right" } else { "" }, DIM, On::Shade);
            if held_left { pen.icon(Icon::Check, grip.right() - 11., grip.y + ((grip.h - 7.) / 2.).floor()); }
            if left && !held_left { acts.push(Action::EquipIn(Hand::Left, a)); }
            if hit.on {
                shown = Some(a);
                seen = Some(if let Some(m) = made {
                    (k.name, format!("Tier {}    {}", m.tier(), m.parts(a)), m.details(a), GOLD)
                } else { (k.name, format!("{}{}", stats(w, a), bound(w, a)), k.blurb.into(), if held { PALE } else { TEXT }) });
            }
            if hit.go { if held { self.nav.sounds.push(3); } else { self.nav.sounds.push(1); acts.push(Action::Equip(a)); } }
        }
        arms.top(3.);
        // A pair of which one has neither half is not told: that there is one is for the finding.
        let some = |pair: Pair| pair.of().iter().any(|r| p.relics.contains(r));
        let head = arms.top(12.);
        if Pair::ALL.iter().any(|&q| some(q)) { pen.line(head, Al::Left, "Relics", GOLD, On::Shade); }
        let ph = ((arms.h + 2.) / 3.).clamp(24., 36.).floor();
        for (i, &pair) in Pair::ALL.iter().enumerate().filter(|(_, q)| some(**q)) {
            let at = arms.top(ph);
            let at = r(at.x, at.y, at.w, ph - 2.);
            let hit = self.nav.item(PAIRS + i as Id, at, None);
            let whole = pair.held(&p.relics);
            pen.nine(Nine::Slot, at, WHITE);
            for (j, rel) in pair.of().into_iter().enumerate() {
                let have = p.relics.contains(&rel);
                let c = r(at.x + 2. + j as f32 * 26., at.y, 24., at.h);
                pen.sprite_mid(self.art.relic(rel), c, if have { WHITE } else { [34, 30, 40, 255] });
                if !have { pen.icon_mid(Icon::Question, c, [200, 190, 200, 255]); }
            }
            let words = r(at.x + 58., at.y + ((at.h - 20.) / 2.).floor(), at.w - 62., 20.);
            pen.line(r(words.x, words.y, words.w, 9.), Al::Left, pair.name(), if whole { GOLD } else { DIM }, On::Shade);
            pen.line(r(words.x, words.y + 11., words.w, 9.), Al::Left, if whole { "whole" } else { "one half of two" }, if whole { TEAL } else { FAINT }, On::Shade);
            if hit.on {
                let of = pair.of();
                let mut text = String::new();
                for rel in of { if p.relics.contains(&rel) { text.push_str(&format!("{}: {}\n", rel.info().name, rel.info().blurb)); } }
                let missing: Vec<&str> = of.iter().filter(|r| !p.relics.contains(r)).map(|r: &Relic| r.info().name).collect();
                if missing.is_empty() { text.push_str(&format!("Together: {}", pair.blurb())); } else { text.push_str(&format!("Missing: {}. The two together do something neither does alone.", missing.join(", "))); }
                seen = Some((pair.name(), String::new(), text, if whole { GOLD } else { TEXT }));
            }
            if hit.go { self.nav.sounds.push(3); }
        }

        // Between them, whatever is lit, looked at properly.
        pen.nine(Nine::Well, mid, WHITE);
        mid = mid.pad(8., 7.);
        if let Some((i, item)) = looked.filter(|_| seen.is_none() || self.satchel.pick.is_some()).and_then(|i| Some((i, p.at(i)?))) {
            let (known, charge) = (w.knows(item), w.lore.charge[item as usize]);
            let info = item.info();
            let show = mid.top(40.);
            pen.cut_to(pen.sheet.glow, show.center(84., 48.), [255, 180, 100, 50]);
            pen.sprite_mid(self.art.item(item, &w.lore), show, WHITE);
            let name = if known { info.name.to_string() } else { heading(&w.lore.unknown[item as usize]) };
            let h = pen.height(&name, mid.w);
            pen.para(mid.top(h), Al::Mid, &name, PALE, On::Shade);
            if charge != Charge::Plain {
                let at = mid.top(12.);
                let word = charge.word();
                let ww = pen.width(word) + 11.;
                let x = (at.x + (at.w - ww) / 2.).round();
                mark(pen, charge, x, at.y + 1.);
                pen.text(x + 11., at.y + 1., word, if charge == Charge::Blessed { BLUE } else { VIOLET }, On::Shade);
            }
            mid.top(4.);
            let kind = match info.family { Family::Potion => "Drink it and find out.", Family::Scroll => "Read it and find out.", _ => "Set it down and find out." };
            let text = if known { info.blurb } else { kind };
            let h = pen.height(text, mid.w);
            pen.para(mid.top(h), Al::Mid, text, TEXT, On::Shade);
            let note = match (charge, info.cruel && known) { (Charge::Blessed, false) => "Half again as strong.", (Charge::Blessed, true) => "Blessed, it is over sooner.", (Charge::Cursed, true) => "Cursed, it lingers. And it is loud.", (Charge::Cursed, false) => "Half as strong, and loud.", _ => "" };
            if known && charge != Charge::Plain && !matches!(info.family, Family::Bomb) { mid.top(3.); pen.para(mid, Al::Mid, note, DIM, On::Shade); }
            if self.satchel.pick == Some(i) {
                let b = mid.foot(bh);
                // The three of them in a row, or the third over the others where words want more room than that.
                let row = b.w >= 146.;
                let bw = if row { (b.w - 8.) / 3. } else { (b.w - 4.) / 2. }.floor();
                let over = if row { r(b.x + (bw + 4.) * 2., b.y, bw, bh) } else { let u = mid.foot(bh + 3.); r(u.x, u.y, u.w, bh) };
                let verb = match info.family { Family::Potion => "Drink", Family::Scroll => "Read", _ => "Set down" };
                if self.button(pen, DO, r(b.x, b.y, bw, bh), verb, true) { acts.push(Action::UseItem(i)); acts.push(Action::Pause(false)); self.satchel.rest(); }
                else if self.button(pen, DO + 1, r(b.x + bw + 4., b.y, bw, bh), "Move", true) { self.satchel.moving = Some(i); self.satchel.pick = None; self.nav.focus = i as Id; }
                else if self.button(pen, DO + 2, over, if w.goes_in() { "Put in" } else if w.lays_it() { "Lay down" } else { "Throw" }, true) { acts.push(Action::Toss(i)); acts.push(Action::Pause(false)); self.satchel.rest(); }
            }
        } else if let Some((name, line, text, c)) = seen {
            let made = shown.and_then(|a| p.loot.get(a).map(|m| (a, m)));
            let full = made.map(|(a, m)| m.name(a));
            let name = full.as_deref().unwrap_or(name);
            if let Some(a) = shown {
                // At twice the size where there is a hand's breadth to spare.
                let s = self.art.held(&p.gear, a);
                let k = if mid.h > 220. && s.w as f32 * 2. <= mid.w { 2. } else { 1. };
                let need = pen.height(name, mid.w) + pen.height(&line, mid.w) + pen.height(&text, mid.w) + 10.;
                let show = mid.top(if made.is_some() { (mid.h - need).clamp(0., s.h as f32 * k + 10.) } else { s.h as f32 * k + 10. });
                pen.cut_to(pen.sheet.glow, show.center(100., show.h + 8.), [255, 180, 100, 50]);
                let b = show.center(s.w as f32 * k, s.h as f32 * k);
                if let Some((_, m)) = made {
                    if show.h > 4. { pen.thumbnail(s, show.center(b.w, b.h.min(show.h)), crate::armory::tint(Some(m), WHITE)); }
                } else { pen.quad(b, [s.x as f32, s.y as f32, s.w as f32, s.h as f32], WHITE, Tex::Atlas); }
                mid.top(3.);
            }
            let h = pen.height(name, mid.w);
            pen.para(mid.top(h + 3.), Al::Mid, name, c, On::Shade);
            if !line.is_empty() { let h = pen.height(&line, mid.w); pen.para(mid.top(h + 4.), Al::Left, &line, TEAL, On::Shade); }
            pen.para(mid, Al::Left, &text, TEXT, On::Shade);
        } else {
            let line = if p.items.is_empty() { "Nothing in the satchel yet." } else { "Pick something to look at it." };
            pen.para(mid.moved(0., (mid.h / 2. - 12.).max(0.)), Al::Mid, line, FAINT, On::Shade);
        }
        if self.nav.focus < ARMS || (ARMS..DO).contains(&self.nav.focus) { self.glow_frame(pen, ctx.dt); }
        // What is being carried rides with the pointer, or sits over the lit slot.
        if let Some(i) = self.satchel.moving && let Some(item) = p.at(i) {
            let (x, y) = if self.satchel.dragged { ctx.press.pointer.unwrap_or_default() } else { let g = self.nav.glide; (g.mid().0, g.mid().1 - 5.) };
            pen.sprite_mid(self.art.item(item, &w.lore), r(x - 12., y - 12., 24., 24.), WHITE);
        }
        let _ = s;
        self.end_window(pen);
        let busy = self.satchel.pick.is_some() || self.satchel.moving.is_some();
        let accept = if self.satchel.moving.is_some() { "Put it here" } else { "Choose" };
        let back = self.footer(ctx, pen, accept, if busy { "Never mind" } else { "Back" });
        if back && busy { let i = self.satchel.pick.or(self.satchel.moving).unwrap_or(0); self.satchel.rest(); self.nav.focus = i as Id; self.nav.sounds.push(2); }
        else if back || (ctx.press.inventory && self.t > ctx.dt) { self.leave(acts); }
    }

    // ------------------------------------------------------------ naming
    pub(crate) fn naming(&mut self, ctx: &Ctx, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        self.scrim(ctx, pen, 0.62);
        let rows: Vec<Item> = Item::ALL.iter().copied().filter(|i| self.satchel.met[*i as usize] && !w.knows(*i)).collect();
        let (bh, step) = (self.thumb(ctx, 18.), self.thumb(ctx, 22.) + 2.);
        let mut room = self.window(ctx, pen, 400., 90. + bh + rows.len() as f32 * step, "Name them");
        let rule = "Put a name to exactly three. If all three are right they are yours. If any is wrong nothing settles, and you are not told which.";
        let h = pen.height(rule, room.w);
        pen.para(room.top(h + 5.), Al::Mid, rule, DIM, On::Shade);
        let foot = room.foot(bh + 3.);
        let view = r(room.x, room.y, room.w - 6., room.h);
        let full = rows.len() as f32 * step;
        let off = self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        for (n, &item) in rows.iter().enumerate() {
            let at = r(view.x, view.y + n as f32 * step - off, view.w, step - 2.);
            let hit = self.nav.slider(n as Id, at, Some(view));
            // Names that could be this: the same sort of thing, and not already known.
            let names: Vec<Item> = Item::ALL.iter().copied().filter(|i| i.info().family == item.info().family && !w.knows(*i)).collect();
            let g = &mut self.satchel.guess[item as usize];
            let mut by = hit.by;
            if hit.go { by = if ctx.press.pointer.is_some_and(|p| ctx.press.up_now && p.0 < at.x + at.w * 0.55) { -1 } else { 1 }; }
            if by != 0 {
                let k = g.and_then(|i| names.iter().position(|n| *n == i)).map_or(0, |i| i as i32 + 1);
                let k = (k + by).rem_euclid(names.len() as i32 + 1);
                *g = if k == 0 { None } else { Some(names[k as usize - 1]) };
                self.nav.sounds.push(0);
            }
            let g = self.satchel.guess[item as usize];
            pen.nine(Nine::Slot, at, WHITE);
            pen.sprite_mid(self.art.item(item, &w.lore), r(at.x + 2., at.y, 22., at.h), WHITE);
            let half = (at.w * 0.5).round();
            pen.line(r(at.x + 27., at.y, half - 30., at.h), Al::Left, &heading(&w.lore.unknown[item as usize]).replace("Scroll marked ", ""), if hit.on { PALE } else { TEXT }, On::Shade);
            let slot = r(at.x + half, at.y, at.w - half - 4., at.h);
            let ay = at.y + ((at.h - 6.) / 2.).floor();
            pen.icon(Icon::ArrowL, slot.x, ay);
            pen.icon(Icon::ArrowR, slot.right() - 6., ay);
            let short = g.map_or("no name", |i| i.info().name.trim_start_matches("Potion of ").trim_start_matches("Scroll of "));
            pen.line(slot.pad(9., 0.), Al::Mid, short, if g.is_some() { GOLD } else { FAINT }, On::Shade);
            if hit.on { pen.nine(Nine::Focus, at, WHITE); }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
        let named: Vec<(Item, Item)> = rows.iter().filter_map(|&i| self.satchel.guess[i as usize].map(|g| (i, g))).collect();
        let twice = named.iter().enumerate().any(|(i, a)| named[..i].iter().any(|b| b.1 == a.1));
        let label = if twice { "The same name twice".to_string() } else if named.len() == 3 { "Swear to it".into() } else { format!("{} of 3 named", named.len()) };
        let b = foot.center(160., bh);
        if self.button(pen, NAME, r(b.x, foot.y + 3., b.w, bh), &label, named.len() == 3 && !twice) { acts.push(Action::Guess(named)); self.end_window(pen); self.close(); return; }
        self.end_window(pen);
        if self.footer(ctx, pen, "Next name", "Back") { self.close(); self.nav.focus = NAME; }
    }

    // ------------------------------------------------------------ the map, unrolled
    pub(crate) fn chart(&mut self, ctx: &Ctx, s: &Settings, pen: &mut Pen, map: &mut MapImage, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        self.scrim(ctx, pen, 0.7);
        // The one thing to focus on is the way out, so the screen still answers to accept.
        let go = self.nav.item(0, r(0., 0., 1., 1.), None).go;
        let tall = ctx.w < 460.;
        let all = r(4., 4., ctx.w - 8., ctx.h - FOOT - 8.);
        let frame = 9.;
        let (lw, lh) = if tall { (0., 92.) } else { (118., 0.) };
        let (aw, ah) = (all.w - lw - frame * 2., all.h - lh - 24. - frame * 2.);
        let k = (aw / w.floor.w as f32).min(ah / w.floor.h as f32).floor().clamp(1., 5.);
        self.chart.update(w, Style::Sheet, k as i32, s.high_contrast, map);
        let (mw, mh) = (map.w as f32, map.h as f32);
        let body_h = if tall { mh + lh } else { mh.max(150.) };
        let sheet = all.center((mw + lw + frame * 2.).max(200.), body_h + 24. + frame * 2.);
        pen.alpha = self.fade_in(self.t / 0.12);
        pen.nine(Nine::Paper, sheet, WHITE);
        // Darker towards the edges, where it has been held.
        let (sh, e, c) = (pen.sheet, sheet.inset(2.), fade([120, 74, 36, 255], 0.3));
        pen.cut_to(sh.fade_v, r(e.x, e.y, e.w, 22.), c);
        pen.cut_to(sh.fade_v_back, r(e.x, e.bottom() - 22., e.w, 22.), c);
        pen.cut_to(sh.fade_h, r(e.x, e.y, 26., e.h), c);
        pen.cut_to(sh.fade_h_back, r(e.right() - 26., e.y, 26., e.h), c);
        let mut b = sheet.inset(frame);
        let (name, _) = w.place();
        // Ink on parchment wants no black edge round it.
        let head = b.top(22.);
        let tw = pen.measure(true, name);
        pen.plain_title(r((head.x + (head.w - tw) / 2.).round(), head.y, tw + 1., 14.), name, BROWN);
        pen.rect(r(b.x + 8., b.y - 4., b.w - 16., 1.), fade(BROWN, 0.35));
        let legend = if tall { b.foot(lh) } else { let l = r(b.right() - lw, b.y, lw, b.h); b.w -= lw; l };
        if chart::dark(w) { pen.para(b.pad(20., b.h / 2. - 14.), Al::Mid, "The ink has run. Find a brazier, or wait.", BROWN, On::Bare); }
        else { let o = b.center(mw, mh); self.plot(ctx, w, pen, map, r(o.x, o.y, mw, mh), o.x, o.y, k); }

        // Only what is on the map is explained.
        let mut keys: Vec<(Icon, &str)> = vec![];
        let mut add = |i: Icon, n: &'static str| if !keys.iter().any(|k| k.0 == i) { keys.push((i, n)); };
        chart::signs(w, |g| add(g.icon, match g.icon {
            Icon::MStairs => "The way down", Icon::MShop => "The counter", Icon::MShrine => "A font", Icon::MVault => "A vault", Icon::MArena => "The scored floor", Icon::MRune => "Plates", Icon::MChest => "A paying room",
            Icon::MNest => "Stolen gems", Icon::MMark => "Your mark", Icon::MDraft => "You felt a draft", Icon::MSkull => "The end of it", _ => "Where you came in",
        }));
        let looks = |l| w.floor.doors.iter().any(|d| chart::look(w, d) == l && chart::known(w, d.room) > 0);
        let doors = [(chart::DoorLook::Locked, "Locked"), (chart::DoorLook::Barred, "Barred"), (chart::DoorLook::Grate, "Grate down")].into_iter().filter(|d| !chart::dark(w) && looks(d.0)).map(|d| d.1).collect::<Vec<_>>();
        let cols = if tall { 2 } else { 1 };
        let cw = (legend.w / cols as f32).floor();
        let mut n = 0;
        let grounds: Vec<_> = gem_core::nature::Bent::ALL.into_iter().filter(|b| self.chart.ground[*b as usize] && !chart::dark(w)).collect();
        // Closer together when there is much to explain, sooner than leave some of it out.
        let pitch = ((legend.h - 14.) / ((keys.len() + doors.len() + grounds.len()).div_ceil(cols).max(2) - 1) as f32).floor().clamp(10., 13.);
        let cell = |n: usize| r(legend.x + 6. + (n % cols) as f32 * cw, legend.y + 3. + (n / cols) as f32 * pitch, cw - 8., 11.);
        let fits = |n: usize| cell(n).bottom() <= legend.bottom() + 1.;
        for (i, name) in keys { if !fits(n) { break; } let c = cell(n); pen.icon(i, c.x, c.y + 1.); pen.line(r(c.x + 13., c.y, c.w - 13., 9.), Al::Left, name, BROWN, On::Bare); n += 1; }
        for name in doors {
            if !fits(n) { break; }
            let c = cell(n);
            // The same three shapes the map uses.
            for y in 0..5i32 { for x in 0..5i32 {
                let (dx, dy) = (x - 2, y - 2);
                let on = match name { "Locked" => dx != 0 || dy != 0, "Barred" => dx.abs() == dy.abs(), _ => x % 2 == 0 };
                if on { pen.rect(r(c.x + 1. + x as f32, c.y + 2. + y as f32, 1., 1.), match name { "Locked" => [160, 92, 20, 255], "Barred" => [120, 40, 30, 255], _ => [60, 56, 74, 255] }); }
            } }
            pen.line(r(c.x + 13., c.y, c.w - 13., 9.), Al::Left, name, BROWN, On::Bare);
            n += 1;
        }
        for b in grounds {
            if !fits(n) { break; }
            let c = cell(n);
            for i in 0..90i32 { if chart::hatch(b, 1., i % 10, i / 10) { let k = chart::hatched(b); pen.rect(r(c.x + (i % 10) as f32, c.y + (i / 10) as f32, 1., 1.), [k[0], k[1], k[2], 255]); } }
            pen.line(r(c.x + 13., c.y, c.w - 13., 9.), Al::Left, chart::ground_name(b), BROWN, On::Bare);
            n += 1;
        }
        pen.dy = 0.;
        pen.alpha = 1.;
        // A reminder that rooms can be marked, where there is room to say so.
        if !tall && ctx.device != Device::Touch {
            let g = bind_glyph(pen, ctx, s, Bind::Mark, 0., 0., false);
            bind_glyph(pen, ctx, s, Bind::Mark, 8., ctx.h - FOOT + 2., true);
            pen.text(12. + g, ctx.h - FOOT + 5., "marks the room you are in", DIM, On::Shade);
        }
        if self.footer(ctx, pen, "", "Back") || go || (ctx.press.map && self.t > ctx.dt) { self.leave(acts); }
    }
}

/// What is over the edge, and what there is to put there instead.
fn bound(w: &World, a: Weapon) -> String {
    if a.info().balls > 0 { return String::new(); }
    let (b, mut s) = (&w.player.gear.bound, String::new());
    if let Some(e) = b.edges[a as usize] { s += &format!("\nBound in {}: {}", e.stuff.row().name, e.stuff.hone().map_or("", |h| h.says)); }
    if let Some(c) = b.coats[a as usize] { s += &format!("\nWet with {}", c.stuff.row().name); }
    let kept: Vec<String> = w.player.craft.store.all().map(|(s, n)| format!("{} {n}", s.row().name)).collect();
    if !kept.is_empty() { s += &format!("\nKept for a forge: {}", kept.join(", ")); }
    s
}
/// A weapon in words and numbers, one to a line: as it is with what is bound to it.
fn stats(w: &World, a: Weapon) -> String {
    let (k, g) = (w.player.gear.info(a), &w.player.gear);
    let (dull, takes, harm) = (g.dull[a as usize], g.bound.takes(a, k, 1.), k.damage + g.bound.hone(a).map_or(0, |h| h.cuts));
    let pace = match takes { t if t < 0.7 => "quick", t if t < 1. => "steady", _ => "slow" };
    let heard = format!("Heard {:.0} paces away", k.noise);
    if a == Weapon::Bow {
        return format!("{} shafts\nCarries {:.0} paces\nHold to draw, let go to shoot\nKick to lower\n{heard}", w.player.arms.arrows, k.reach);
    }
    if a == Weapon::Staff {
        return format!("{} ether per spell\nHeavy strikes with the haft\nReach {:.1} paces\nPace {pace}, {takes:.1}s\n{heard}", w.player.craft.spell.cost(), k.reach);
    }
    if k.balls > 0 {
        let fuel = match a {
            Weapon::Ram => "Powder and a stone".into(),
            Weapon::Caster => "Powder and a filled bulb".into(),
            Weapon::Bailiff => format!("{} of 2 chambers loaded", w.player.arms.loaded),
            Weapon::Pistol | Weapon::Blunderbuss if !w.player.arms.conserve => format!("Takes powder, or {:.0} ether", gem_core::tuning::ether::ETHER_SHOT),
            _ => "Takes powder".into(),
        };
        return format!("Damage {}{}\nCarries {:.0} paces\n{fuel}\nPace {pace}, {takes:.1}s\n{heard}", k.damage, if k.balls > 1 { format!(", {} balls", k.balls) } else { String::new() }, k.reach);
    }
    let edge = match dull { _ if a == Weapon::Found && g.piece.as_ref().is_some_and(|p| !p.edged()) => "none", d if d <= 0. => "keen", d if d < gem_core::tuning::gear::MENDS_AT => "nicked", d if d < 1. => "going", _ => "blunt" };
    format!("Damage {}, edge {edge}\nReach {:.1} paces\nSweep {:.0} degrees\nPace {pace}, {:.1}s\n{heard}", harm, k.reach, k.arc * 2., takes)
}
