//! Choose a fitting, see what it will cost and ask for it on the next step. A turn of the list spends nothing.

use crate::draw::*;
use crate::hud::bind_glyph;
use crate::icons::Icon;
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::Ui;
use crate::*;

/// Keep the contrast of the miniature while using the stock's own colour.
pub(crate) fn tint(made: Option<gem_core::make::Make>, base: Color) -> Color {
    let Some(m) = made else { return base };
    let [r, g, b] = m.colour().map(|c| ((c as u16 + 255) / 2) as u8);
    [((r as u16 * base[0] as u16) / 255) as u8, ((g as u16 * base[1] as u16) / 255) as u8, ((b as u16 * base[2] as u16) / 255) as u8, base[3]]
}
/// What colour a make is named in, and how many marks stand under it. Whoever uses the colour writes `Grade::word` or draws the marks too.
pub(crate) fn grade(m: gem_core::make::Make) -> (Color, u8) {
    use gem_core::make::Grade;
    let [r, g, b] = m.grade().rgb();
    ([r, g, b, 255], if let Grade::Tier(n) = m.grade() { n } else { 5 })
}

const PRACTICE: Id = 250;
const HELD: Id = 300;
const APPLY: Id = 400;
const PIN: Id = 401;
const FIND: Id = 500;
const LEFT_HAND: Id = 402;
const LAY_ARM: Id = 403;
const STOW_ARM: Id = 404;
const THROW_ARM: Id = 405;
const SHOULDER: Id = 406;
const UNARMED: Id = 251;

#[derive(Default)]
pub(crate) struct Choices {
    at: Option<(bool, u32, Weapon, Option<gem_core::make::Make>, Option<(Weapon, gem_core::make::Make)>, [Option<Weapon>; 6])>,
    rows: Vec<(Id, &'static str, String, String, bool, Option<Weapon>)>,
    status: String,
}

impl Ui {
    pub(crate) fn armory(&mut self, ctx: &Ctx, s: &mut Settings, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(w) = ctx.world else { return };
        let p = &w.player;
        self.scrim(ctx, pen, 0.62);
        let tall = ctx.w < 460.;
        let fitting = self.direct == Some(crate::ui::Screen::Armory) && w.outfitter() && w.depth == 0;
        let title = if fitting { "Marek the Outfitter" } else { "Arms and runes" };
        let mut room = self.window(ctx, pen, 600., if tall { 580. } else { 350. }, title);
        let bh = self.thumb(ctx, 19.);
        let head = room.top(15.);
        pen.line(head, Al::Left, &format!("{} gems    Stair {}    {} ether", p.gems, w.toll, p.ether.floor()), GOLD, On::Shade);
        let grounded = w.arm_on_floor();
        let straps = p.slung_arms();
        use gem_core::wield::Hand;
        let reachable = w.open_pack().and_then(|i| w.satchel_arm(i));
        let (weight, burdened) = load_words(p, grounded);
        pen.line(room.top(14.), Al::Left, &weight, if burdened { ORANGE } else { DIM }, On::Shade);
        if ctx.device == Device::Keyboard && !fitting {
            let at = room.top(15.);
            let mut x = at.x;
            let order = Bind::LOADOUT.into_iter().zip(["Left", "Back", "Right", "Stow"]);
            let width = order.clone().map(|(key, name)| bind_glyph(pen, ctx, s, key, 0., 0., false) + pen.width(name) + 10.).sum::<f32>();
            if width + pen.width("In play") + 12. <= at.w {
                x += pen.text(x, at.y + 3., "In play", DIM, On::Shade) + 12.;
                for (key, name) in order {
                    x += bind_glyph(pen, ctx, s, key, x, at.y, true) + 4.;
                    x += pen.text(x, at.y + 3., name, PALE, On::Shade) + 6.;
                }
            }
        }
        let mut tip = head;
        for (key, name) in [(Bind::Quick, "Quick"), (Bind::Heavy, "Heavy")] {
            let name_w = pen.width(name);
            let key_w = bind_glyph(pen, ctx, s, key, 0., 0., false);
            let at = tip.foot_right(name_w + key_w + 12.);
            bind_glyph(pen, ctx, s, key, at.x + 7., at.y - 2., true);
            pen.line(r(at.right() - name_w, at.y, name_w, 10.), Al::Right, name, DIM, On::Shade);
        }
        if fitting {
            let words = gem_core::folk::OUTFITTER.hello;
            let h = pen.height(words, room.w);
            pen.para(room.top(h + 5.), Al::Left, words, TEXT, On::Shade);
        }
        let view = if tall {
            let list = room.top((room.h * 0.48).floor());
            room.top(8.);
            r(list.x, list.y, list.w - 6., list.h)
        } else {
            let list = room.left((room.w * 0.46).floor());
            room.left(11.);
            list
        };
        // One list includes the whole rack, even when only the nearest arms fit beside the belt.
        let mut choices = std::mem::take(&mut self.choices);
        let first_view = choices.at.is_none();
        let at = Some((fitting, w.time.to_bits(), p.weapon, p.loot.get(p.weapon), p.loot.offer, [p.weapon_in(Hand::Right), p.weapon_in(Hand::Left), straps[0], straps[1], p.back_weapon(), grounded]));
        if choices.at != at {
            choices.at = at;
            choices.status = w.arms_hint();
            choices.rows.clear();
            for (n, group, name, note, live) in w.bench_choices() {
                if n == 20 {
                    choices.rows.push((PRACTICE, "Outfits", "Practice yard".into(), "Try the arms, a hanging lamp and a pool. Pause to return. Your run waits here. Nothing comes back with you.".into(), true, None));
                }
                if fitting && !(20..=30).contains(&n) { continue; }
                let arm = n.checked_sub(40).and_then(|i| Weapon::from_index(i as usize));
                if arm.is_some_and(|a| p.weapons.contains(&a)) { continue; }
                let arm = match n { 108 | 109 | 113 => p.loot.offer.map(|q| q.0), 100..=107 | 112 => Some(p.weapon), 20..=30 => w.outfit_arm(n), _ => arm };
                choices.rows.push((n as Id, group, name, note, live && (n != 7 || w.bite_pending()), arm));
            }
            for (j, (w, m)) in p.loot.finds().enumerate().skip(1).filter(|_| !fitting) {
                choices.rows.push((FIND + j as Id, "Packed weapons", m.name(w), format!("{}\n{}", m.parts(w), m.details(w)), true, Some(w)));
            }
            if !fitting {
                let note = "Stow held weapons. Tap Attack to punch, hold for power, or press Guard to shove.".into();
                choices.rows.push((UNARMED, "Hands", "Unarmed".into(), note, Hand::ALL.into_iter().any(|h| p.weapon_in(h).is_some()) || self.ready.is_some(), None));
            }
            for &a in p.weapons.iter().filter(|_| !fitting) {
                let info = p.gear.info(a);
                let (name, note) = match p.loot.get(a) {
                    Some(m) => (m.name(a), format!("{}\n{}", m.parts(a), m.details(a))),
                    None => (info.name.to_string(), format!("{}\nReach {:.1}    Recovery {:.2}s", info.blurb, info.reach, info.recovery)),
                };
                let location = weapon_where(p, a, grounded);
                choices.rows.push((HELD + a as Id, location, name, note, p.visible_weapon_in(gem_core::wield::Hand::Right) != Some(a) && (Some(a) != grounded || Some(a) == reachable), Some(a)));
            }
            if (self.selected == 6 || self.selected == 0) && w.bite_pending() { self.selected = 7; self.nav.focus = 7; }
        }
        let made = |n: Id, a: Weapon| if n >= FIND { p.loot.finds().nth((n - FIND) as usize).map(|q| q.1) } else if matches!(n, 108 | 109 | 113) { p.loot.offer.map(|q| q.1) } else { p.loot.get(a) };
        let rows = &choices.rows;
        if !rows.iter().any(|row| row.0 == self.selected) {
            let other = match self.selected {
                116..=118 => self.selected + 3,
                119..=121 => self.selected - 3,
                id if id == gem_core::village_jobs::DELIVER_SUPPLIES as Id => gem_core::village_jobs::COLLECT_SUPPLIES as Id,
                id if id == gem_core::village_jobs::COLLECT_SUPPLIES as Id => gem_core::village_jobs::DELIVER_SUPPLIES as Id,
                _ => 0,
            };
            self.selected = rows.iter().find(|row| row.0 == other).or_else(|| rows.first()).map_or(0, |row| row.0);
            self.nav.focus = self.selected;
        }
        if self.nav.focus == 0 { self.nav.focus = self.selected; }
        let mut last = "";
        let mut height = 0.;
        let mut boxes = Vec::with_capacity(rows.len());
        let mut starts = vec![];
        for (_, group, name, _, _, _) in rows {
            let first = *group != last;
            if first { starts.push(boxes.len()); height += 15.; last = group; }
            let h = bh.max(pen.height(name, view.w - 27.) + 6.);
            boxes.push((height, h, first));
            height += h + 2.;
        }
        if first_view && let Some(i) = rows.iter().position(|row| row.0 == self.selected) {
            let i = if self.selected == 20 { i.saturating_sub(1) } else { i };
            self.scroll_to = (boxes[i].0 - 15.).clamp(0., (height - view.h).max(0.));
            self.scroll = self.scroll_to;
        }
        // The card is beside the list or below it. Moving onto it must not scroll the choice away.
        let focus = self.nav.focus;
        if matches!(focus, APPLY | PIN | LEFT_HAND | LAY_ARM | STOW_ARM | THROW_ARM | SHOULDER) { self.nav.focus = self.selected; }
        let offset = self.scrolled(ctx, view, height);
        self.nav.focus = focus;
        pen.clip = Some(view.moved(0., pen.dy));
        for (index, ((id, group, name, _, live, weapon), (top, h, first))) in rows.iter().zip(boxes).enumerate() {
            let at = r(view.x, view.y + top - offset, view.w, h);
            let hit = self.nav.slider(*id, at, Some(view));
            if hit.on && (!self.nav.pointing || hit.go || hit.held) { self.selected = *id; }
            if hit.by != 0 && *id == focus {
                let here = starts.partition_point(|i| *i <= index) - 1;
                let next = (here as i32 + hit.by).rem_euclid(starts.len() as i32) as usize;
                self.selected = rows[starts[next]].0;
                self.nav.focus = self.selected;
                self.nav.sounds.push(0);
            }
            if hit.go { self.nav.focus = APPLY; self.nav.sounds.push(1); }
            if at.bottom() <= view.y || at.y >= view.bottom() + 15. { continue; }
            if first {
                pen.line(r(at.x + 2., at.y - 14., at.w - 32., 13.), Al::Left, group, GOLD, On::Shade);
                if ctx.device != Device::Touch {
                    pen.icon(Icon::ArrowL, at.right() - 23., at.y - 11.);
                    pen.icon(Icon::ArrowR, at.right() - 11., at.y - 11.);
                }
            }
            let chosen = self.selected == *id;
            pen.nine(if chosen { Nine::Belt } else { Nine::Slot }, at, WHITE);
            if hit.on { pen.rect(r(at.x, at.y + 2., 2., at.h - 4.), GOLD); }
            let badge = r(at.x + 3., at.y + 2., 16., at.h - 4.);
            if let Some(a) = *weapon { pen.thumbnail(self.art.held(&p.gear, a), badge, tint(made(*id, a), WHITE)); }
            else if *id == s.quick as Id { pen.icon_mid(Icon::Star, badge, GOLD); }
            else if chosen { pen.icon_mid(Icon::ArrowR, badge, PALE); }
            let h = pen.height(name, at.w - 27.);
            pen.para(r(at.x + 21., at.y + ((at.h - h) / 2.).floor() + 1., at.w - 27., h), Al::Left, name, if chosen { PALE } else if *live { TEXT } else { DIM }, On::Shade);
        }
        pen.clip = None;
        self.scrollbar(pen, view, height);
        if let Some((id, _, name, note, live, weapon)) = rows.iter().find(|r| r.0 == self.selected) {
            pen.nine(Nine::Well, room, WHITE);
            let mut card = room.pad(7., 6.);
            let mut buttons = card.foot(bh);
            if (HELD..FIND).contains(id) && let Some(who) = *weapon {
                let space = if p.fits_back(who) { "Fits the shoulder strap" }
                    else { match who.sling() { Some(0) => "Fits the hip loop", Some(_) => "Fits the satchel strap", None => "Hands only" } };
                pen.line(card.foot(14.), Al::Left, space, DIM, On::Shade);
                if w.can_lay_arm(who) {
                    card.foot(3.);
                    let mut row = card.foot(bh);
                    let stow = w.can_stow_arm(who);
                    let throw = w.throwable_weapon() == Some(who);
                    let width = (row.w - 6. * (u8::from(stow) + u8::from(throw)) as f32)
                        / (1 + u8::from(stow) + u8::from(throw)) as f32;
                    if stow {
                        let at = row.left(width);
                        row.left(6.);
                        if self.button(pen, STOW_ARM, at, "Stow", true) { acts.push(Action::StowArm(who)); }
                    }
                    if throw {
                        let at = row.foot_right(width);
                        row.w -= 6.;
                        if self.button(pen, THROW_ARM, at, "Throw", true) { acts.push(Action::ThrowArm); }
                    }
                    if self.button(pen, LAY_ARM, row, "Set down", true) {
                        acts.push(Action::LayArm(who));
                        choices.at = None;
                        self.nav.focus = *id;
                    }
                }
            }
            let can_pin = matches!(*id, 1..=6 | 8..=19);
            if can_pin {
                let b = buttons.foot_right((buttons.w * 0.47).floor());
                buttons.w -= 4.;
                let pinned = s.quick as Id == *id;
                if self.button(pen, PIN, b, if pinned { "On Quick" } else { "Set Quick" }, !pinned) {
                    s.quick = *id as u8;
                    acts.push(Action::SettingsChanged);
                }
            }
            let grip = (HELD..FIND).contains(id).then_some(*weapon).flatten().filter(|a| Some(*a) != grounded || Some(*a) == reachable);
            if let Some(a) = grip {
                let shoulder = p.fits_back(a) && Some(a) != grounded && p.back_weapon() != Some(a);
                let width = ((buttons.w - if shoulder { 8. } else { 4. }) / if shoulder { 3. } else { 2. }).floor();
                if shoulder {
                    let b = buttons.foot_right(width);
                    buttons.w -= 4.;
                    if self.button(pen, SHOULDER, b, "Back", true) { acts.push(Action::AssignBack(a)); }
                }
                let b = buttons.left(width);
                buttons.x += 4.;
                buttons.w -= 4.;
                let text = if Some(a) == grounded { "Draw L" } else { "Equip L" };
                if self.button(pen, LEFT_HAND, b, text, p.weapon_in(Hand::Left) != Some(a)) {
                    acts.push(Action::AssignLoadout(Hand::Left, a));
                    self.nav.focus = *id;
                    self.nav.pointing = false;
                }
            }
            let label = match *id {
                5 => "Use", 6 if w.biting() => "Stop eating", 6 => "Take a bite", 7 => "Spend gem", 8 => "Release", 15 => "Use", 16 => "Load",
                1..=4 | 10 | 12 | 14 => "Next", 20..=30 if fitting => "Accept outfit", 20..=30 => "Take outfit", 40..=64 => "Buy",
                72..=76 => "Fit head", 77 => "Fill", 78 => "Rehearse", 80..=95 => "Fit pattern",
                108 => "Equip find", 109 => "Salvage", 110 => "Forge", 111 => "Next", 112 | 113 => "Inspect", 114 => "Next", 115 => "Hone",
                116..=118 => "Reserve", 119..=121 => "Collect",
                id if id == gem_core::village_jobs::FORGE_WATCH as Id => "Forge coat",
                id if id == gem_core::village_jobs::DELIVER_SUPPLIES as Id => "Deliver supplies",
                id if id == gem_core::village_jobs::COLLECT_SUPPLIES as Id => "Collect iron",
                PRACTICE => "Enter yard",
                UNARMED => if *live { "Go unarmed" } else { "Unarmed" },
                FIND.. => "Compare",
                HELD.. => if *live && grounded.is_some() && grounded == *weapon { "Draw R" } else if *live { "Equip R" }
                    else if grounded.is_some() && grounded == *weapon { "On satchel" } else { "In hand" }, _ => "Apply",
            };
            if self.button(pen, APPLY, buttons, label, grip.map_or(*live, |a| p.weapon_in(Hand::Right) != Some(a))) {
                if *id == PRACTICE { acts.push(Action::Practice); }
                else if *id == UNARMED { acts.push(Action::SheathLoadout); }
                else if *id >= FIND && let Some((w, m)) = p.loot.finds().nth((*id - FIND) as usize) {
                    acts.push(Action::ChooseFind(w, m.seed()));
                    choices.at = None;
                } else if let Some(a) = *weapon && (HELD..FIND).contains(id) {
                    acts.push(Action::AssignLoadout(Hand::Right, a));
                } else { acts.push(Action::Bench(*id as u8)); }
                self.nav.focus = if *id >= FIND { 108 } else { *id };
                if *id >= FIND { self.selected = 108; }
                self.nav.pointing = false;
            }
            // A weapon that is there to be had says under its name how rare it is.
            let rare = if *id >= HELD || matches!(*id, 108 | 109 | 113) { weapon.and_then(|a| made(*id, a)) } else { None };
            let title = rare.map_or_else(|| name.clone(), |m| format!("{name}\n{}", m.grade().word()));
            let mut heading = card.top((pen.height(&title, card.w - 37.) + 3.).max(28.));
            let badge = heading.left(32.).inset(1.);
            if (gem_core::village_jobs::FORGE_WATCH as Id..=gem_core::village_jobs::COLLECT_SUPPLIES as Id).contains(id) { pen.icon_mid(Icon::Hammer, badge, GOLD); }
            else if *id == UNARMED { pen.icon_mid(Icon::Fist, badge, GOLD); }
            else {
                let a = weapon.unwrap_or(p.weapon);
                pen.thumbnail(self.art.held(&p.gear, a), badge, tint(made(*id, a), WHITE));
            }
            heading.left(5.);
            pen.para(heading, Al::Left, &title, if *id == 7 { ORANGE } else { rare.map_or(GOLD, |m| grade(m).0) }, On::Shade);
            let part = if fitting || *id <= 11 || *id >= 100 { note } else { &choices.status };
            let mut words = |text: &str, c| {
                let h = pen.height(text, card.w);
                if h > 0. && h + 4. <= card.h { pen.para(card.top(h + 4.), Al::Left, text, c, On::Shade); }
            };
            let fresh = w.notice_at == w.time && &w.notice != part && &w.notice != note;
            if fresh && *id == 78 { words(&w.notice, PALE); }
            words(part, if *id == 7 { ORANGE } else { TEAL });
            if note != part { words(note, TEXT); }
            if fresh && *id != 78 { words(&w.notice, PALE); }
            if matches!(*id, 108 | 109 | 113) && let Some((a, m)) = p.loot.offer {
                let compare = w.compare_loot();
                if !note.contains(&compare) { words(&compare, TEXT); }
                let (old, c) = p.loot.get(a).map_or_else(|| (a.info().name.to_owned(), DIM), |it| (format!("{}   {}", it.name(a), it.grade().word()), grade(it).0));
                words(&format!("Against {old}"), c);
                if *id != 113 { words(&m.parts(a), grade(m).0); }
            } else if (100..=112).contains(id) && let Some(m) = p.loot.get(p.weapon) {
                words(&format!("{}   {}", m.name(p.weapon), m.grade().word()), grade(m).0);
                if *id != 112 { words(&m.parts(p.weapon), TEXT); }
                if m.awake(p) { words("The mark is awake.", TEAL); }
            }
            let help = match *id {
                1 | 2 => "The first stroke acts before the second. Reverse them to change what happens.",
                3 => "Use a staff for a point, line or planted foot. An impact travels with a hit or shot.",
                4 => "A broad cut spreads the work. Draw can sift out one liquid.",
                6 | 7 => "Eating takes time. Press Eat again to stop before the gem is gone.",
                12 if s.toggle_heavy => "Heavy starts a draw. Press again to loose. Kick cancels.",
                12 => "Hold Attack to draw. Release to loose. Kick cancels.",
                14 => "Choose a tool, then use it from the next row. Set that row on Quick to use the tool in play.",
                _ => "Each change takes one step. Casting and using return you to play.",
            };
            if !fitting { words(help, DIM); }
        }
        self.choices = choices;
        self.end_window(pen);
        if self.footer(ctx, pen, "Choose", if fitting { "Leave" } else { "Satchel" }) || ctx.press.inventory && self.t > ctx.dt {
            self.close();
            self.nav.focus = 29;
        }
    }
}


pub(crate) fn load_words(player: &gem_core::Player, grounded: Option<Weapon>) -> (String, bool) {
    let load = player.carry_class(grounded);
    let stride = ((1. - load.gait(true)) * 100.).round() as u32;
    let pace = if stride > 0 { format!("Run -{stride}%") } else { "Full speed".into() };
    (format!("{} · {:.1} kg · {pace}", load.name(), player.carried_kg(grounded)), stride > 0)
}


pub(crate) fn weapon_where(player: &gem_core::Player, weapon: Weapon, grounded: Option<Weapon>) -> &'static str {
    use gem_core::wield::Hand;
    let [hip, satchel] = player.slung_arms();
    if Some(weapon) == grounded { "Satchel on ground" }
    else if player.weapon_in(Hand::Right) == Some(weapon) { "Right hand" }
    else if player.weapon_in(Hand::Left) == Some(weapon) { "Left hand" }
    else if player.back_weapon() == Some(weapon) { "Shoulder strap" }
    else if hip == Some(weapon) { "Hip loop" }
    else if satchel == Some(weapon) { "Satchel strap" }
    else { "Packed" }
}
