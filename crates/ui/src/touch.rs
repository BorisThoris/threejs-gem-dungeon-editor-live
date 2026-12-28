//! Controls for fingers. The interface decides where they are and draws them; the shell turns fingers into input.
//!
//! Each frame, after `Ui::frame`, the shell asks `Ui::touch_regions` (empty when touch is off or a menu is up) and, for each
//! finger that goes down, `Ui::touch_at`. A finger owns what it landed on until it lifts:
//!
//! * `Touch::Stick`: walk by the finger's offset from where it landed, full speed at `STICK_REACH`. The base appears
//!   under the finger wherever it lands in the zone. Tell the overlay with `Ui::touch_stick(Some((from, to)))` so the thumb
//!   is drawn, and `None` on release.
//! * `Touch::Run` is a switch: flip sprinting on each tap, and call `touch_held` with it while sprinting is on.
//! * Attack, Guard and Heavy stay down and can turn the view. Report what is down with `touch_held` so it lights up.
//!
//! * `Touch::Look` is the right half of the screen under the buttons: turn the view by how far the finger moves in it.
//!
//! `Pause`, `Map` and `Bag` are the shell's `Press::{pause, map, inventory}`.

use crate::draw::*;
use crate::hud;
use crate::icons::Icon;
use crate::inspect;
use crate::ui::{FOOT, Ui};
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch { Stick, Use, Attack, Offhand, Kick, Jump, Low, Lamp, Bar, Run, Pause, Map, Bag, /// A belt slot, 0..=3.
    Slot(u8), /// Drag anywhere in it to look around; report the drag, not the place.
    Look, /// The next weapon you own.
    Next, /// Chalk on this room's floor, for the map.
    Mark, /// Puts one key down. Only there while there is one.
    DropKey, /// The power over matter that is to hand: held is held.
    Power, /// A tool of the inspector's: tell the game, as its key would.
    Tool(Tool), Heavy, Quick, Guard, ThrowArm }
/// Something a finger can land on, in interface pixels: a rectangle for the stick's zone, the map and the belt; a circle
/// inscribed in the rectangle for the round buttons. Rectangles already include a margin for the size of a thumb.
#[derive(Clone, Copy, Debug)]
pub struct TouchRegion { pub what: Touch, pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub round: bool }
impl TouchRegion {
    pub fn has(&self, x: f32, y: f32) -> bool {
        let (dx, dy) = (x - self.x - self.w / 2., y - self.y - self.h / 2.);
        if self.round { dx.hypot(dy) <= self.w / 2. } else { dx.abs() <= self.w / 2. && dy.abs() <= self.h / 2. }
    }
}
/// How far the thumb travels for full speed, in interface pixels.
pub const STICK_REACH: f32 = 30.;

#[derive(Default)]
pub struct Overlay { regions: Vec<TouchRegion>, held: Vec<Touch>, stick: Option<((f32, f32), (f32, f32))> }
impl Overlay { pub fn clear(&mut self) { self.regions.clear(); } }

impl Ui {
    /// Where fingers can land right now. Empty whenever the overlay is not on screen; menus take the pointer instead.
    pub fn touch_regions(&self) -> &[TouchRegion] { &self.touch.regions }
    /// What a finger landing here takes hold of. Buttons win over the stick's zone.
    pub fn touch_at(&self, x: f32, y: f32) -> Option<Touch> { self.touch.regions.iter().rev().find(|t| t.has(x, y)).map(|t| t.what) }
    /// What is being pressed, so it can be drawn pressed.
    pub fn touch_held(&mut self, held: &[Touch]) { self.touch.held.clear(); self.touch.held.extend_from_slice(held); }
    /// Where the stick's finger landed and where it is now.
    pub fn touch_stick(&mut self, stick: Option<((f32, f32), (f32, f32))>) { self.touch.stick = stick; }

    pub(crate) fn plane_touch(&mut self, ctx: &Ctx, pen: &mut Pen, ready: bool) {
        let half = (ctx.w * 0.5).round();
        let top = (ctx.h * 0.38).round();
        for (what, b) in [(Touch::Look, r(half, 0., ctx.w - half, ctx.h - FOOT)), (Touch::Stick, r(0., top, half, ctx.h - top - FOOT))] {
            self.touch.regions.push(TouchRegion { what, x: b.x, y: b.y, w: b.w, h: b.h, round: false });
        }
        let base = self.touch.stick.map_or((52., ctx.h - 64.), |(from, _)| from);
        let thumb = self.touch.stick.map_or(base, |(from, to)| {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let k = (STICK_REACH / dx.hypot(dy).max(0.01)).min(1.);
            (from.0 + dx * k, from.1 + dy * k)
        });
        let sheet = pen.sheet;
        pen.cut(sheet.disc_big, base.0 - 38., base.1 - 38., fade(INK, 0.38));
        pen.cut(sheet.ring_big, base.0 - 38., base.1 - 38., fade(TEAL, 0.4));
        pen.cut(sheet.disc, thumb.0 - 19., thumb.1 - 19., fade(TEAL, 0.46));
        for (what, x, y, label, colour) in [
            (Touch::Use, ctx.w - 30., ctx.h - 60., "Use", if ready { GOLD } else { DIM }),
            (Touch::Pause, ctx.w - 30., 28., "Back", TEXT),
            (Touch::Map, 45., 28., "Directory", TEXT),
        ] {
            let b = r(x - 34., y - 16., 68., 32.).and(r(4., 0., ctx.w - 8., ctx.h));
            pen.nine(crate::sheet::Nine::Tag, b, WHITE);
            pen.line(b, Al::Mid, label, colour, On::World);
            self.touch.regions.push(TouchRegion { what, x: b.x, y: b.y - 5., w: b.w, h: b.h + 10., round: false });
        }
    }

    pub(crate) fn touch_overlay(&mut self, ctx: &Ctx, w: &World, pen: &mut Pen, s: &Settings) {
        let (cw, ch, left) = (ctx.w, ctx.h, s.left_touch);
        let sheet = pen.sheet;
        self.touch.regions.clear();
        // Everything stands on the strip, not on the edge of the glass.
        let floor = ch - crate::strip(cw);
        let half = (cw / 2.).round();
        let side = |x: f32| if left { cw - x } else { x };
        let zone = r(if left { cw - half + 1. } else { 0. }, (floor * 0.34).round(), half - 1., (floor * 0.66).round());
        self.touch.regions.push(TouchRegion { what: Touch::Look, x: if left { 0. } else { half }, y: 0., w: cw - half, h: floor, round: false });
        self.touch.regions.push(TouchRegion { what: Touch::Stick, x: zone.x, y: zone.y, w: zone.w, h: zone.h, round: false });
        let (base, thumb) = match self.touch.stick {
            Some((a, b)) => { let (dx, dy) = (b.0 - a.0, b.1 - a.1); let k = (STICK_REACH / dx.hypot(dy).max(0.01)).min(1.); (a, (a.0 + dx * k, a.1 + dy * k)) }
            None => ((side(54.), floor - 48.), (side(54.), floor - 48.)),
        };
        let lit = self.touch.stick.is_some();
        pen.cut(sheet.disc_big, base.0 - 38., base.1 - 38., [11, 9, 13, 96]);
        pen.cut(sheet.ring_big, base.0 - 38., base.1 - 38., fade(TEXT, if lit { 0.6 } else { 0.32 }));
        pen.cut(sheet.disc, thumb.0 - 19., thumb.1 - 19., fade(if lit { GOLD } else { TEXT }, if lit { 0.7 } else { 0.34 }));

        // Attack under the thumb; the rest in an arc around it, in the order they are needed.
        let at = |dx: f32, dy: f32| (side(cw - dx), floor - dy);
        let weapon = w.player.visible_weapon_in(w.player.weapon_hand());
        let guard = if w.player.weapon.uses_shafts() || w.player.weapon.info().balls > 0 { Touch::Heavy } else { Touch::Guard };
        let can_use = w.prompt.as_ref().is_some_and(|p| p.ok) || s.simple && w.bars_ahead().is_some();
        for (what, (x, y), icon, live) in [
            (Touch::Attack, at(70., 66.), Icon::Sword, true), (Touch::Use, at(26., 90.), Icon::Hand, can_use),
            (Touch::Offhand, at(26., 44.), Icon::Sword, true), (Touch::Kick, at(26., 136.), Icon::Kick, true),
            (Touch::Run, at(70., 22.), Icon::Boot, true), (Touch::Lamp, at(70., 112.), Icon::Lamp1, true), (Touch::Bar, at(114., 88.), Icon::Kit, w.player.kits > 0),
            (guard, at(114., 42.), Icon::Fist, true),
            (Touch::Next, if floor < 270. { at(158., 22.) } else { at(114., 134.) }, Icon::Turn, w.player.weapons.len() > 1 || weapon.is_none() && !w.player.weapons.is_empty()), (Touch::Quick, at(158., 112.), Icon::Turn, true),
            (Touch::Power, at(158., 66.), crate::strip::power_icon(w), self.power.ready(w)),
            (Touch::Jump, at(202., 44.), Icon::Boot, true), (Touch::Low, at(202., 88.), Icon::Boot, true),
            (Touch::ThrowArm, at(202., 134.), Icon::Hand, w.throwable_weapon().is_some()),
        ] {
            let down = self.touch.held.contains(&what) || what == Touch::Low && w.player.motion.low;
            pen.cut(sheet.disc, x - 19., y - 19., if down { fade(GOLD, 0.55) } else { [11, 9, 13, 120] });
            pen.cut(sheet.ring, x - 19., y - 19., fade(if matches!(what, Touch::Use | Touch::Power) && live { GOLD } else { TEXT }, if live { 0.75 } else { 0.28 }));
            let busy = match what { Touch::Attack => hud::recovering(w, false), Touch::Kick => hud::recovering(w, true), _ => 0. };
            let face = r(x - 19., y - 19., 38., 38.);
            let c = fade(WHITE, if live && busy <= 0. { 0.95 } else { 0.4 });
            if matches!(what, Touch::Guard | Touch::Heavy | Touch::Quick | Touch::Jump | Touch::Low | Touch::ThrowArm) { pen.line(face, Al::Mid, match what { Touch::Heavy => "Heavy", Touch::Guard if w.player.unarmed() && !w.player.can_guard_with_shield() => "Shove", Touch::Guard => "Guard", Touch::Jump => "Jump", Touch::Low => "Low", Touch::ThrowArm => "Throw", _ => "Quick" }, c, On::Strip); } else if what == Touch::Attack {
                if self.ready.is_some() { pen.line(face, Al::Mid, "Use item", c, On::Strip); }
                else if let Some(weapon) = weapon { pen.whole(self.art.held(&w.player.gear, weapon), face.inset(5.), crate::armory::tint(w.player.loot.get(weapon), c)); }
                else { pen.line(face, Al::Mid, if w.player.unarmed() { "Punch" } else { "Attack" }, c, On::Strip); }
            } else if what == Touch::Offhand && w.player.unarmed() && w.player.free_fist(gem_core::wield::Hand::Left) {
                pen.line(face, Al::Mid, "L punch", c, On::Strip);
            } else { pen.icon_mid(icon, face, c); }
            if what == Touch::Power {
                let k = crate::power::pays(w);
                pen.line(r(x - 19., y - 14., 38., 8.), Al::Mid, w.player.craft.power.name(), if live { PALE } else { DIM }, On::Strip);
                pen.line(r(x - 19., y + 6., 38., 8.), Al::Mid, &crate::power::cost(w), if k { TEXT } else { ORANGE }, On::Strip);
            }
            if what == Touch::Attack && let Some(charge) = w.player.fist_charge() {
                hud::bar(pen, r(x - 10., y + 9., 20., 4.), charge, GOLD);
            } else if busy > 0. { hud::bar(pen, r(x - 10., y + 9., 20., 4.), 1. - busy, GOLD); }
            self.touch.regions.push(TouchRegion { what, x: x - 22., y: y - 22., w: 44., h: 44., round: true });
        }
        let map = hud::corner(ctx);
        self.touch.regions.push(TouchRegion { what: Touch::Map, x: map.x, y: map.y, w: map.w, h: map.h, round: false });
        // The mark is beside the bag, for what the floor has noticed is said under the map.
        // Over the mark, what was taken up is laid down again; a key goes before it, from where the keys are counted.
        let lay = w.player.keys == 0 && w.can_lay_hand_weapon();
        let drop = left && w.player.keys > 0;
        let release = (lay || drop).then_some((Touch::DropKey, Icon::ArrowD, 1., 0.));
        for (what, icon, i, k) in [(Touch::Pause, Icon::Bars, 0., 0.), (Touch::Bag, Icon::Bag, 0., 1.), (Touch::Mark, Icon::MMark, 1., 1.)].into_iter().chain(release) {
            let b = r(map.x - 28. - i * 32., map.y + k * 30., 24., 24.);
            pen.nine(crate::sheet::Nine::Belt, b, if self.touch.held.contains(&what) { GOLD } else { WHITE });
            pen.icon_mid(icon, b, WHITE);
            self.touch.regions.push(TouchRegion { what, x: b.x - 4., y: b.y - 3., w: 32., h: 30., round: false });
        }
        // The count of keys on the strip is where one is put down.
        if w.player.keys > 0 && !left { let k = crate::strip::keys(ctx); self.touch.regions.push(TouchRegion { what: Touch::DropKey, x: k.x, y: k.y, w: k.w, h: k.h, round: false }); pen.icon(Icon::ArrowD, k.x + 8., k.y - 5.); }
        for (i, s) in crate::strip::belt(ctx).iter().enumerate() {
            self.touch.regions.push(TouchRegion { what: Touch::Slot(i as u8), x: s.x - 1., y: s.y - 6., w: s.w + 2., h: s.h + 12., round: false });
        }
        // The inspector's own, over the stick's zone.
        let mut tool = |t: Tool, b: R| self.touch.regions.push(TouchRegion { what: Touch::Tool(t), x: b.x, y: b.y, w: b.w, h: b.h, round: false });
        match ctx.panel {
            Some(p) => for (t, b) in inspect::buttons(ctx, p, self.hud.panel_y) { tool(t, b); },
            None if ctx.tools => { inspect::draw_way_in(pen, self.hud.panel_y); tool(Tool::Panel, inspect::way_in(self.hud.panel_y)); }
            None => {}
        }
    }
}
