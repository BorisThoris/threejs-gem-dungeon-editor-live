//! Packing on the floor. The marks follow the leather through the camera. Only the hand is kept here.
//! The things inside it are the very same loose things that can burn, fall or be picked up.
use crate::draw::*;
use crate::hud::{PadButton, bind_glyph, pad_glyph};
use crate::icons::Icon;
use crate::nav::{Id, Nav};
use crate::sheet::Nine;
use crate::*;
use gem_core::tuning::bags::{BELT, BOTTOM, DEEP, WIDE};
use gem_core::wield::{Hand, LoadSlot, Support};

mod arms;
use arms::Choice;

#[derive(Default)]
pub(crate) struct GroundPack {
    pub(crate) bag: Option<usize>, pub(crate) guest: bool, pub(crate) age: f32, held: Option<(usize, Item)>, from: (f32, f32),
    pressed: Option<usize>, moved: bool, selected: bool,
    arm_pressed: Option<Choice>, other_pressed: Option<Choice>, arm_page: usize, show_arms: bool,
    /// Which place a pad has lit, once one is in hand. The number of a place here is its number on the belt and in the satchel.
    pub(crate) lights: Option<Nav>,
    /// The pocket the hand is over. What is held stays over the last one while the pointer is between two.
    near: Option<usize>, /// The hand in the picture of the room, for whoever draws that.
    pub(crate) reach: Option<Reach>,
}

/// Time from bringing the satchel into view to freeing both hands.
pub const SET_DOWN: f32 = 0.56;
/// Time from reaching for the bag to swinging it up to the shoulder.
pub const PUT_ON: f32 = 0.53;
const END: usize = BELT + WIDE * DEEP;
const WEAR: usize = END;
const LEAVE: usize = END + 1;
/// How large a pocket is to a pad looking for the next place, in interface pixels, as the belt's are. Drawn as large as they are,
/// they reach under the arms and would hide some of those from it.
const STEP: f32 = 24.;

impl Ui {
    pub fn visiting_pack(&self) -> bool { self.ground.guest }
    pub fn packing(&self) -> bool { self.ground.bag.is_some() }
    pub fn leave_pack(&mut self) { self.ground = GroundPack::default(); }
    pub fn open_pack(&mut self, i: usize) { self.ground = GroundPack { bag: Some(i), ..Default::default() }; }

    pub fn inspect_pack(&mut self, i: usize) { self.ground = GroundPack { bag: Some(i), guest: true, ..Default::default() }; }
    pub(crate) fn ground_pack(&mut self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen, acts: &mut Vec<Action>) {
        let Some(i) = self.ground.bag else { return };
        if ctx.press.back || ctx.press.pause {
            if self.ground.held.take().is_none() {
                if self.ground.guest { self.leave_pack(); } else { acts.push(Action::WearPack); }
            }
            self.ground.arm_pressed = None;
            self.ground.other_pressed = None;
            return;
        }
        let touch = ctx.device == Device::Touch;
        self.status(ctx, w, s, pen, touch);
        self.share_hint(ctx, w, s, pen);
        let hand = &mut self.ground;
        let p = ctx.press;
        let all = w.satchel_holds(i);
        let capacity = (w.floor.things[i].n as usize).saturating_sub(BELT).min(WIDE * DEEP);
        let full = all.len() >= capacity;
        let mut items = [None; END];
        let mut slots = [R::default(); END];
        slots[..BELT].copy_from_slice(&crate::strip::belt(ctx));
        for (j, a) in items.iter_mut().take(BELT).enumerate() { *a = w.player.at(j); }
        for &(k, place) in &all { items[BELT + place] = Item::from_index(w.floor.things[k].n as usize); }

        // A whole pocket catches the pointer, even for a thing as narrow as the end of a scroll.
        let point = |j| {
            let (x, y) = w.satchel_spot(i, j).unwrap();
            (ctx.to_screen)(x, y, BOTTOM + 0.1)
        };
        let (a, b, c) = (point(0), point(1), point(WIDE));
        let side = (a.0 - b.0).abs().min((a.1 - c.1).abs()).clamp(16., ctx.h * 0.32);
        for j in 0..WIDE * DEEP {
            let (x, y) = point(j);
            slots[BELT + j] = r(x - side * 0.5, y - side * 0.5, side, side);
        }
        let bh = if touch { 32. } else { 21. };
        let wear = if hand.guest { R::default() } else { r(ctx.w - 116., 7., 109., bh) };
        let leave = r(ctx.w - 116., if hand.guest { 7. } else { bh + 11. }, 109., bh);
        let width = if ctx.w < 460. { 96. } else { 116. };
        let label = r(7., 7., width, 23.);
        pen.nine(Nine::Tag, label, WHITE);
        pen.icon_mid(Icon::Bag, r(label.x + 4., label.y, 13., label.h), WHITE);
        pen.line(label.pad(19., 0.), Al::Left, "Satchel", GOLD, On::Shade);
        pen.line(label.pad(6., 0.), Al::Right, &format!("{} / {}", all.len(), capacity), if full { ORANGE } else { TEXT }, On::Shade);

        let ready = s.calm || hand.age >= SET_DOWN;
        let pad = ctx.device == Device::Pad;
        if pad {
            let first = (BELT..END).find(|&j| items[j].is_some()).unwrap_or(BELT);
            let nav = hand.lights.get_or_insert_with(|| { let mut n = Nav::default(); n.enter(first as Id); n });
            nav.begin(&if ready { Press { pointer: None, ..p } } else { Press::default() });
            // An owner's belt is not a visitor's to choose from, and neither is the wearing of the bag.
            for (j, at) in slots.iter().enumerate().skip(if hand.guest { BELT } else { 0 }) {
                nav.item(j as Id, if j < BELT { *at } else { at.center(STEP, STEP) }, None);
            }
            if !hand.guest { nav.item(WEAR as Id, wear, None); }
            nav.item(LEAVE as Id, leave, None);
            acts.extend(nav.sounds.drain(..).map(Action::Sound));
        }
        let over_arms = !hand.guest && arms::draw(hand, ctx, w, &self.art, pen, acts, label.bottom() + 5., ready);
        // A mouse that lies still somewhere has no say while a pad is in hand.
        let pointer = p.pointer.filter(|_| !pad);
        let lit = hand.lights.as_ref().filter(|_| pad && ready);
        let picks = lit.is_some_and(Nav::went);
        let over = lit.map(|n| n.focus as usize).or_else(|| pointer.filter(|_| ready).and_then(|q| {
            if wear.has(q) { return Some(WEAR); }
            if leave.has(q) { return Some(LEAVE); }
            if over_arms { return None; }
            slots.iter().position(|at| at.inset(-1.).has(q))
        }));
        let at = over.filter(|&j| j < END);
        if hand.held.is_some_and(|(j, item)| items[j] != Some(item)) { hand.held = None; }
        // One press of a pad takes a thing up and the next puts it down, as two clicks do.
        let takes = picks && !hand.guest && hand.held.is_none() && at.is_some();
        if p.down_now || picks {
            hand.pressed = over;
            hand.selected = hand.held.is_some();
            hand.from = pointer.unwrap_or_default();
            hand.moved = false;
            if !hand.guest && hand.held.is_none() { hand.held = at.and_then(|j| Some((j, items[j]?))); }
        }
        if let Some(q) = pointer && (q.0 - hand.from.0).hypot(q.1 - hand.from.1) > 4. { hand.moved = true; }
        let can = |from: usize, to: usize| !(from < BELT && to >= BELT && items[to].is_none() && full);
        let mut message = String::new();
        if !hand.guest && hand.held.is_none() && !p.up_now
            && let Some(to) = p.belt_key.filter(|&j| j < BELT)
            && let Some(from) = at.filter(|&j| j != to)
            && let Some(item) = items[from] {
            acts.push(Action::Pack(i, from, to, item));
            acts.push(Action::Sound(1));
            message = format!("{} · Belt {}", w.short_name(item), to + 1);
        }
        if takes { hand.pressed = None; }
        else if p.up_now || picks {
            if over == hand.pressed && over == Some(WEAR) { acts.push(Action::WearPack); }
            else if over == hand.pressed && over == Some(LEAVE) { self.leave_pack(); return; }
            else if hand.guest && over == hand.pressed && let Some(j) = at.filter(|&j| j >= BELT) && let Some(item) = items[j] {
                acts.push(Action::Share(gem_core::share::Share::Request(i, j - BELT, item)));
                message = "Asked the owner".into();
            } else if let Some((from, item)) = hand.held {
                let quick = p.quick_move && at == Some(from);
                let dest = if quick {
                    let mut other = if from < BELT { BELT..END } else { 0..BELT };
                    other.find(|&j| items[j].is_none())
                } else { at };
                if let Some(to) = dest && from != to && can(from, to) {
                    acts.push(Action::Pack(i, from, to, item));
                    acts.push(Action::Sound(1));
                } else if quick || dest.is_some_and(|to| !can(from, to)) {
                    message = if from < BELT { "Satchel full" } else { "Belt full" }.into();
                    acts.push(Action::Sound(3));
                }
                if quick || hand.selected || hand.moved || dest != Some(from) || hand.pressed != Some(from) { hand.held = None; }
            }
            hand.pressed = None;
        } else if !p.held && hand.pressed.is_some() { hand.held = None; hand.pressed = None; }

        for (n, button, word) in [(WEAR, wear, "Close and wear"), (LEAVE, leave, if hand.guest { "Close" } else { "Leave here" })] {
            if n == WEAR && hand.guest { continue; }
            pen.nine(if over == Some(n) { Nine::ButtonOn } else { Nine::Button }, button, WHITE);
            pen.line(button, Al::Mid, word, PALE, On::Shade);
        }
        if !hand.guest && !touch && bind_glyph(pen, ctx, s, Bind::Inventory, 0., 0., false) <= 17. {
            bind_glyph(pen, ctx, s, Bind::Inventory, wear.x + 4., wear.y + 4., true);
        }
        if pad {
            let keys = r(leave.x, leave.bottom() + 4., leave.w, 18.);
            pen.nine(Nine::Tag, keys, WHITE);
            let (yes, no) = if hand.guest { ("Ask", "Close") } else if hand.held.is_some() { ("Put", "Cancel") } else { (if at.is_some() { "Take" } else { "Choose" }, "Wear") };
            for (x, button, word) in [(keys.x + 6., PadButton::A, yes), (keys.x + 56., PadButton::B, no)] {
                pad_glyph(pen, x, keys.y + 3., button);
                pen.line(r(x + 15., keys.y, 34., keys.h), Al::Left, word, TEXT, On::Shade);
            }
        }
        if hand.age < SET_DOWN && !s.calm { return; }
        hand.near = match at { Some(j) => j.checked_sub(BELT), None => hand.near.filter(|_| hand.held.is_some()) };
        if !hand.guest { hand.reach = Some(Reach { over: hand.near, holds: hand.held.map(|(j, item)| (item, j.checked_sub(BELT))) }); }
        for (j, &slot) in slots.iter().enumerate() {
            let here = at == Some(j);
            let held = hand.held.is_some_and(|(k, _)| k == j);
            let empty = items[j].is_none();
            if !here && !held && hand.held.is_none() && empty && j >= BELT {
                pen.rect(slot.center(3., 1.), fade(PALE, 0.72));
                pen.rect(slot.center(1., 3.), fade(PALE, 0.72));
            }
            if !here && !held && (hand.held.is_none() || !empty) { continue; }
            let color = match hand.held {
                Some((k, _)) if !can(k, j) => RED,
                Some(_) if empty => TEAL,
                _ => GOLD,
            };
            let b = slot.inset(if j < BELT { -1. } else { 3. });
            if here { pen.rect(b, fade(color, 0.12)); }
            for x in [b.x, b.right() - 6.] { for y in [b.y, b.bottom() - 6.] {
                let c = fade(color, if here || held { 1. } else { 0.55 });
                pen.rect(r(x, if y == b.y { y } else { y + 5. }, 6., 1.), c);
                pen.rect(r(if x == b.x { x } else { x + 5. }, y, 1., 6.), c);
            } }
            if empty && j >= BELT {
                pen.rect(b.center(7., 1.), color);
                pen.rect(b.center(1., 7.), color);
            }
        }
        if let Some((from, item)) = hand.held {
            message = match at {
                Some(to) if !can(from, to) => "Satchel full".into(),
                Some(to) if to != from => match items[to] {
                    Some(other) => format!("Swap {} for {}", w.short_name(item), w.short_name(other)),
                    None => format!("{}  /  {}", w.short_name(item), if to < BELT { "Move to belt" } else { "Stow here" }),
                },
                _ => format!("{}  /  Choose a place", w.short_name(item)),
            };
            // Over the leather the glove has it. The belt is not in the room, so there it is a picture.
            let hangs = if pad { at.map(|j| slots[j].mid()) } else { pointer }.filter(|_| hand.near.is_none());
            if let Some((x, y)) = hangs {
                let ghost = r(x - 12., y - if touch || pad { 40. } else { 19. }, 24., 24.);
                pen.cut_to(pen.sheet.glow, ghost.inset(-9.), fade(GOLD, 0.7));
                pen.sprite_mid(self.art.item(item, &w.lore), ghost.moved(1., 2.), INK);
                pen.sprite_mid(self.art.item(item, &w.lore), ghost, WHITE);
            }
        } else if hand.guest && message.is_empty() {
            message = at.filter(|&j| j >= BELT).and_then(|j| items[j]).map_or_else(|| "Choose a find to request".into(), |item| format!("Request {}", w.short_name(item)));
        } else if message.is_empty() {
            message = at.and_then(|j| items[j]).map(|item| crate::satchel::heading(&w.name_of(item)))
                .unwrap_or_else(|| if touch { "Drag between satchel and belt" } else if pad { "Pick a thing to move or swap" } else { "Drag to move or swap    Shift + click: to or from belt" }.into());
        }
        let y = ctx.h - crate::strip(ctx.w) - if touch { 21. } else { 32. };
        let width = (pen.width(&message) + 18.).min(ctx.w - 16.);
        let tag = r((ctx.w - width) / 2., y, width, 18.);
        pen.nine(Nine::Tag, tag, WHITE);
        pen.line(tag.pad(6., 0.), Al::Mid, &message, TEXT, On::Shade);
    }
}
