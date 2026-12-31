//! The status strip along the foot of the screen: life and money, what is in hand, a face, the belt, the lantern.

use crate::chart;
use crate::draw::*;
use crate::hud::{bar, bind_glyph, mark, recovering};
use crate::icons::Icon;
use crate::matter::{self, ETHER, Now, STEEL};
use crate::portraits::Mood;
use crate::sheet::Nine;
use crate::sights::bearing;
use crate::ui::Ui;
use crate::*;
use gem_core::craft::edge_rgb;
use gem_core::tuning::craft::EDGE_TAKES;
use gem_core::tuning::ether::ETHER_SHOT;
use gem_core::tuning::gear::{BLOW_CHIPS, MENDS_AT};
use gem_core::tuning::{BANDS, OIL_MAX};

/// Large type on a small window: the lowest there is.
pub(crate) fn low(ctx: &Ctx) -> bool { ctx.h < 270. }
/// How tall the status strip is in interface pixels. Hands and weapons should rise from its upper edge.
pub const STRIP: f32 = 36.;

/// The eye by the lantern, its word and its colour: by the light there is on the player, unless `seen`, for a guard asks after no light.
fn watched_look(exposure: f32, seen: bool) -> (Icon, &'static str, Color) {
    if seen { (Icon::EyeOpen, "Seen", RED) }
    else if exposure > 0.62 { (Icon::EyeOpen, "In plain sight", ORANGE) }
    else if exposure > 0.28 { (Icon::EyeHalf, "Half seen", TEXT) }
    else { (Icon::EyeShut, "Hidden", DIM) }
}

/// How far the key of a slot sticks up over it.
const KEYS_UP: f32 = 11.;
/// Where each block sits: corners, except the face, which is its niche.
struct Lay { y: f32, face: R, zoom: f32, life: (f32, f32), ether: R, bag: (f32, f32), arms: (f32, f32), belt: (f32, f32), lamp: (f32, f32) }
fn lay(ctx: &Ctx) -> Lay {
    let y = ctx.h - STRIP;
    // In large type there is no room for the lantern in the row: it stands on the edge, and the face moves over.
    let packed = packed(ctx);
    let mid = (ctx.w / 2.).round() + if packed { 45. } else { 0. };
    // The face stands proud of the strip, twice life size wherever there is height to spare.
    let zoom = if ctx.h >= 330. { 2. } else { 1. };
    let f = 24. * zoom + 6.;
    let face = r(mid - f / 2., y + 34. - f, f, f);
    let edge = if ctx.w < 600. { 5. } else { 8f32.max(mid - 312.) };
    let bag = edge + 79.;
    // The vessel takes what room there is between the arms and the face.
    let vw = (face.x - bag - 24. - 98. - 12.).clamp(14., 50.);
    let ether = r(face.x - 4. - vw, y + 5., vw, 28.);
    Lay { y, face, zoom, life: (edge, y), ether, bag: (bag, y), arms: (ether.x - 101., y), belt: (face.right() + 8., y), lamp: if packed { (ctx.w - 82., y - 41.) } else { (ctx.w - edge.max(8.) - 86., y) } }
}
/// Whether the row is too short for everything that belongs in it.
fn packed(ctx: &Ctx) -> bool { ctx.w < 460. }
/// What the lantern stands on where it is over the row: clear of the keys that stick up from the belt.
fn lamp_plate(ctx: &Ctx) -> R { let l = lay(ctx); r(l.lamp.0 - 4., l.y - 39., ctx.w - l.lamp.0 + 4., 35.) }
/// The picture of the power that is to hand.
pub(crate) fn power_icon(w: &World) -> Icon { [Icon::PowerSet, Icon::PowerDraw, Icon::PowerMend][w.player.craft.power as usize] }
/// How far apart the hearts stand.
fn heart_step(w: &World) -> f32 { let n = w.player.max_lives.max(w.player.lives); if n > 7 { (76. / n as f32).floor() } else { 11. } }
pub fn anchors(ctx: &Ctx, w: &World) -> Anchors {
    let l = lay(ctx);
    let arms = |x: f32, y: f32| (l.arms.0 + x, l.arms.1 + y);
    Anchors {
        lives: (l.life.0 + (w.player.lives - 1).max(0) as f32 * heart_step(w) + 5., l.life.1 + 11.), gems: (l.life.0 + 5., l.life.1 + 26.),
        ether: (l.ether.mid().0.round(), l.ether.y + 3.), charges: arms(60., 12.), weapon: arms(20., 19.), lamp: (l.lamp.0 + 5., l.lamp.1 + 25.), face: l.face.mid(), belt: belt(ctx).map(R::mid),
    }
}
/// The four belt slots.
pub fn belt(ctx: &Ctx) -> [R; 4] { let (x, y) = lay(ctx).belt; std::array::from_fn(|i| r(x + i as f32 * 26., y + 8., 24., 24.)) }

/// Seconds a new wound is called by its name.
const NAMED: f32 = 5.;
/// The picture and the colour of what can be wrong with the player.
pub fn ail_look(a: gem_core::wounds::Ail) -> (Icon, Color) {
    use gem_core::wounds::Ail::*;
    match a { Bleed => (Icon::Blood, [246, 128, 110, 255]), Chill => (Icon::Cold, [150, 214, 246, 255]), Burn => (Icon::Burn, ORANGE), Arm => (Icon::ArmHurt, PALE), Leg => (Icon::LegHurt, PALE) }
}

impl Ui {
    /// What is the matter with the player, on the strip's edge over the hearts: a picture for each, how bad it is under it, and
    /// for a while after it was dealt its name and how long it will last.
    fn wounds(&mut self, ctx: &Ctx, w: &World, pen: &mut Pen, at: (f32, f32), tab: f32) {
        use gem_core::wounds::Ail;
        let o = &w.player.wounds;
        if let Some(a) = &mut self.hud.ail { a.1 += ctx.dt; if a.1 > NAMED || !o.shows(a.0) { self.hud.ail = None; } }
        let name = self.hud.ail.map(|(a, _)| (a, format!("{} {}s", a.name(), o.left(a).ceil() as i32)));
        let long = Ail::ALL.into_iter().filter(|a| o.shows(*a)).count() as f32 * 11. + name.as_ref().map_or(0., |(_, n)| pen.width(n) + 1.);
        // What would run into the tab stands above it.
        let at = if at.0 + long > tab { (at.0, at.1 - 15.) } else { at };
        let mut x = at.0;
        for a in Ail::ALL.into_iter().filter(|a| o.shows(*a)) {
            let (icon, c) = ail_look(a);
            if pen.contrast { pen.rect(r(x - 1., at.1 - 14., 9., 13.), INK); }
            pen.icon(icon, x, at.1 - 13.);
            pen.rect(r(x - 1., at.1 - 5., 9., 4.), INK);
            pen.rect(r(x, at.1 - 4., 7., 2.), [66, 58, 72, 255]);
            pen.rect(r(x, at.1 - 4., (7. * o.of(a)).ceil(), 2.), c);
            x += 11.;
        }
        if let Some((a, n)) = name { pen.text(x + 1., at.1 - 12., &n, ail_look(a).1, On::World); }
    }
    /// Which side of the screen the Warden pulls from, -1 to 1.
    pub(crate) fn pulled_to(&self, ctx: &Ctx, w: &World) -> f32 { let a = bearing(ctx, w, self.matter.puller.0, self.matter.puller.1); a.sin() }
    pub(crate) fn status(&mut self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen) {
        let (p, l) = (&w.player, lay(ctx));
        let high = ctx.h - l.y;
        let jar = l.ether.inset(2.);
        let heart = (l.life.0, l.life.1 + 7.);
        self.matter.update(&Now { ether: p.ether, lives: p.lives, yaw: ctx.view.yaw, dt: ctx.dt, calm: s.calm, jar, heart, step: heart_step(w) });
        let lean = self.pulled_to(ctx, w);
        self.matter.fray(pen, ctx.w, l.y, lean);
        pen.rect(r(0., l.y, ctx.w, high), if pen.contrast { INK } else { [30, 25, 35, 255] });
        if !pen.contrast { pen.cut_to(pen.sheet.fade_v_back, r(0., l.y + 4., ctx.w, high - 4.), [6, 4, 8, 190]); }
        for (i, c) in [INK, STEEL[0], STEEL[1], INK].into_iter().enumerate() { pen.rect(r(0., l.y + i as f32, ctx.w, 1.), c); }
        // Seams between the blocks, each with a rivet, where there is room for one.
        if high < 40. {
            for (x, from, to) in [(l.arms.0 - 8., l.bag.0 + 24., l.arms.0), (l.belt.0 + 108., l.belt.0 + 104., l.lamp.0 - 4.)] {
                if x < from || x > to { continue; }
                pen.rect(r(x, l.y + 4., 1., high - 4.), INK);
                pen.rect(r(x + 1., l.y + 4., 1., high - 4.), [66, 58, 72, 255]);
                pen.rect(r(x - 1., l.y + 1., 3., 2.), [170, 158, 172, 255]);
            }
        }

        // Every life lost has left its mark, and the last one is holding the strip together.
        for i in p.lives.max(0)..p.max_lives { matter::dent(pen, heart.0 + i as f32 * heart_step(w), l.y); }
        if p.lives <= 1 { for (x, lean) in [(l.arms.0 - 16., 1.), (l.face.right() + 3., 1.), (l.lamp.0 - 4., -1.)] { matter::crack(pen, x, l.y, high, lean); } }
        let near = w.fires.iter().map(|f| f.heat * (1. - (f.x as f32 + 0.5 - p.x).hypot(f.y as f32 + 0.5 - p.y) / 4.5)).fold(0., f32::max);
        self.hud.warm += (near - self.hud.warm) * (1. - (-ctx.dt * 3.).exp());
        matter::embers(pen, ctx.w, ctx.h, self.hud.warm, self.hud.clock, s.calm);

        let kick = |t: f32| (1. - t / 0.22).clamp(0., 1.);
        let (gem_kick, life_kick) = (kick(self.hud.gems_t), kick(self.hud.lives_t));
        let (x, y) = l.life;
        let n = p.max_lives.max(p.lives);
        let step = heart_step(w);
        for i in 0..n {
            let lift = if i == p.lives || i + 1 == p.lives { (life_kick * 3.).round() } else { 0. };
            let whole = i < p.lives && !(self.matter.built.is_some() && i + 1 == p.lives);
            pen.icon(if whole { Icon::Heart } else { Icon::HeartEmpty }, x + i as f32 * step, y + 7. - lift);
        }
        // Poison creeps along over them. When it is at the end of them it takes one.
        if p.ill > 0.02 {
            let long = (n as f32 * step - 2.).min(76.);
            pen.rect(r(x - 1., y + 2., long + 2., 4.), INK);
            pen.rect(r(x, y + 3., (long * p.ill).ceil(), 2.), VIOLET);
        }
        // Plates go under the hearts they stand in front of, in as many lengths as there are blows left in a whole suit.
        let suit = p.gear.armour();
        if suit > 0. {
            let (long, blows) = ((n as f32 * step - 2.).min(76.), (1. / BLOW_CHIPS).ceil());
            pen.rect(r(x - 1., y + 16., long + 2., 4.), INK);
            pen.rect(r(x, y + 17., (long * suit).ceil(), 2.), STEEL[1]);
            pen.rect(r(x, y + 17., (long * suit).ceil(), 1.), PALE);
            for k in 1..blows as i32 { pen.rect(r((x + long * k as f32 / blows).round(), y + 17., 1., 2.), INK); }
        }
        // The powers' tab stands on the strip's edge too, and begins further left the more it says.
        let (tab, _) = crate::power::tab_at(ctx, w, s, pen, l.ether.right());
        self.wounds(ctx, w, pen, (x, l.y), tab);
        // The count answers when its pixels land, not when they set out; lost gems have none coming.
        let (lit, coming) = self.matter.landing();
        let hop = if s.calm { 0. } else if coming || lit > 0. { lit } else { gem_kick };
        let lit = if s.flashes { lit } else { 0. };
        if lit > 0. { pen.cut_to(pen.sheet.glow, r(x - 7., y + 15., 24., 24.), fade(self.matter.blink.1, lit * 0.7)); }
        pen.icon(Icon::Gem, x, y + 22. - (hop * 3.).round());
        let from = pen.out.len();
        let mut tx = x + 13. + pen.title(r(x + 13., y + 18., 40., 14.), Al::Left, &p.gems.to_string(), if lit > 0.35 { ETHER } else { PALE }) + 4.;
        self.matter.loosen(pen, from, lean, 0.35);
        if w.toll > 0 {
            let paid = p.gems >= w.toll;
            tx += pen.text(tx, y + 24., &format!("of {}", w.toll), if paid { TEAL } else { ORANGE }, On::Shade) + 4.;
            if paid { pen.icon(Icon::Check, tx, y + 25.); }
        }
        for (icon, n, dy) in [(Icon::Key, p.keys, 7.), (Icon::Kit, p.kits, 22.)] {
            if n == 0 { continue; }
            let (iw, ih) = pen.icon_size(icon);
            pen.icon(icon, l.bag.0 + ((11. - iw) / 2.).floor(), l.bag.1 + dy + ((9. - ih) / 2.).round());
            pen.text(l.bag.0 + 14., l.bag.1 + dy + 1., &n.to_string(), TEXT, On::Shade);
        }

        // What is in hand, what else you own, and what there is to load it with.
        let (x, y) = l.arms;
        let well = r(x, y + 5., 40., 28.);
        pen.nine(Nine::Well, well, WHITE);
        let made = p.loot.get(p.weapon);
        use gem_core::wield::Hand;
        let live = p.weapon.info().balls > 0;
        let shield = |h| p.shield_selected(h) || p.gear.shield_in(h).is_some() && p.shield_free(h);
        let split = p.visible_weapon_in(Hand::Right).is_none() || p.lamp_hand() == Hand::Right || p.visible_weapon_in(Hand::Left).is_some() || Hand::ALL.into_iter().any(|h| p.torch_selected(h) || shield(h));
        if split {
            for (i, h) in [Hand::Left, Hand::Right].into_iter().enumerate() {
                let at = r(well.x + 2. + i as f32 * 18., well.y + 2., 18., 23.);
                let held = r(at.x, at.y, at.w, 14.);
                if let Some(a) = p.visible_weapon_in(h) {
                    pen.whole(self.art.held(&p.gear, a), held, crate::armory::tint(p.loot.get(a), WHITE));
                } else if let Some(t) = p.gear.torch_in(h).filter(|_| p.torch_selected(h)) {
                    pen.sprite_mid(self.art.torch[0], held, if t.lit { WHITE } else { DIM });
                } else if shield(h) {
                    pen.icon_mid(Icon::Guard, held, if p.shield_lowered(h) { DIM } else { WHITE });
                } else if p.lamp_hand() == h && p.lamp_hand_free() {
                    pen.icon_mid(if p.lamp_up { Icon::Lamp0 } else { Icon::Lamp3 }, held, WHITE);
                }
                pen.line(r(at.x, at.y + 15., at.w, 8.), Al::Mid, if h == Hand::Left { "L" } else { "R" }, TEXT, On::Shade);
            }
        } else {
            pen.whole(self.art.held(&p.gear, p.weapon), well.inset(2.), crate::armory::tint(made, if recovering(w, false) > 0. { [150, 140, 150, 255] } else { WHITE }));
            if let Some(m) = made {
                let [rune, green, blue] = m.inlay();
                let (rare, marks) = crate::armory::grade(m);
                for i in 0..marks {
                    pen.rect(r(well.x + 3. + i as f32 * 5., well.bottom() - 3., 4., 2.), if m.enchant() != 0 { [rune, green, blue, 255] } else { rare });
                }
            }
            // How much edge is left on it, once some is gone.
            let dull = p.gear.dull[p.weapon as usize];
            let bound = (p.gear.bound.edges[p.weapon as usize], p.gear.bound.coats[p.weapon as usize]);
            if let (Some(e), false) = (bound.0, live) {
                // What is bound over it goes first.
                let long = (32. * e.left as f32 / EDGE_TAKES as f32).ceil().min(32.);
                let c = edge_rgb(e.stuff);
                pen.rect(r(well.x + 3., well.bottom() - 6., 34., 4.), INK);
                pen.rect(r(well.x + 4., well.bottom() - 5., long, 2.), [c[0], c[1], c[2], 255]);
                pen.icon(crate::forge::sign(e.stuff), well.right() - 10., well.y + 3.);
            } else if !live && dull > 0. {
                pen.rect(r(well.x + 3., well.bottom() - 5., 34., 3.), INK);
                pen.rect(r(well.x + 4., well.bottom() - 4., 32., 1.), [110, 40, 40, 255]);
                pen.rect(r(well.x + 4., well.bottom() - 4., (32. * (1. - dull)).round(), 1.), if dull >= MENDS_AT { ORANGE } else { PALE });
            }
            // What it is wet with, and a notch for each blow that is good for.
            if let (Some(k), false) = (bound.1, live) {
                pen.icon(crate::forge::sign(k.stuff), well.x + 3., well.y + 3.);
                // What is full of itself holds more than there is room for notches.
                if let Some(m) = made.filter(|m| m.material() == k.stuff) {
                    pen.rect(r(well.x + 12., well.y + 3., 26., 5.), INK);
                    pen.rect(r(well.x + 13., well.y + 4., (24. * k.left as f32 / gem_core::tuning::uniques::LEECH_HOLDS as f32).ceil().min(24.), 3.), crate::armory::grade(m).0);
                } else { for i in 0..k.left { let at = r(well.x + 13. + i as f32 * 3., well.y + 4., 1., 5.); pen.rect(at.inset(-1.), INK); pen.rect(at, PALE); } }
            }
        }
        if p.weapon == Weapon::Crossbow {
            let line = if p.crossbow_loaded() { format!("{} · ready", p.arms.arrows) } else { format!("{} shafts", p.arms.arrows) };
            pen.line(r(x + 45., y + 6., 53., 11.), Al::Left, &line, PALE, On::Shade);
            bar(pen, r(x + 45., y + 17., 50., 4.), p.crossbow_load_progress(), GOLD);
        } else if p.weapon == Weapon::Bow {
            pen.line(r(x + 45., y + 6., 53., 11.), Al::Left, &format!("{} shafts", p.arms.arrows), PALE, On::Shade);
            bar(pen, r(x + 45., y + 17., 50., 4.), p.arms.draw, GOLD);
        } else if p.weapon == Weapon::Staff {
            pen.line(r(x + 45., y + 6., 53., 11.), Al::Left, &format!("{} ether", p.craft.spell.cost()), if p.ether >= p.craft.spell.cost() { ETHER } else { RED }, On::Shade);
        } else if p.weapon == Weapon::Bailiff {
            for j in 0..2 {
                pen.icon_tint(Icon::Shot, x + 45. + 10. * j as f32, y + 8., if j < p.arms.loaded { WHITE } else { FAINT });
            }
            pen.line(r(x + 66., y + 6., 31., 12.), Al::Left, &format!("+{}", p.charges), DIM, On::Shade);
            if p.arms.load > 0. { bar(pen, r(x + 45., y + 17., 50., 4.), 1. - p.arms.load / gem_core::tuning::arms::LOAD, GOLD); }
        } else if live || p.weapons.iter().any(|a| a.info().balls > 0) {
            // Out of powder it fires ether: what is left in the vessel, counted in shots.
            let ether = p.ether_round();
            let (shots, c) = if ether { ((p.ether / ETHER_SHOT) as i32, ETHER) } else { (p.charges, if p.charges <= 0 { RED } else { PALE }) };
            if ether { pen.icon(Icon::Drop, x + 47., y + 8.); } else { pen.icon(Icon::Shot, x + 46., y + 9.); }
            pen.title(r(x + 57., y + 5., 40., 14.), Al::Left, &shots.to_string(), if live { c } else { DIM });
        }
        let from = p.weapons.iter().position(|a| *a == p.weapon).unwrap_or(0).saturating_sub(5);
        for (i, &a) in p.weapons.iter().skip(from).take(6).enumerate() {
            let (ax, ay) = (x + 45. + i as f32 * if p.weapons.len() > 5 { 9. } else { 11. }, y + 22.);
            let held = Hand::ALL.into_iter().any(|hand| p.visible_weapon_in(hand) == Some(a));
            pen.thumbnail(self.art.held(&p.gear, a), r(ax, ay, 8., 8.), crate::armory::tint(p.loot.get(a), if held { WHITE } else { [182, 172, 188, 255] }));
            if held { pen.rect(r(ax, ay + 9., 8., 1.), GOLD); }
        }

        for (i, at) in belt(ctx).iter().enumerate() {
            let up = self.raised == Some(i) && p.at(i).is_some();
            let ready = self.ready.is_some_and(|(slot, item)| slot == i && p.at(i) == Some(item));
            let using = p.using.filter(|u| u.slot as usize == i && (!u.spent() || p.at(i).is_none()));
            pen.nine(Nine::Belt, *at, if up || ready { GOLD } else if using.is_some() { TEAL } else { WHITE });
            if pen.contrast { pen.rect(at.inset(3.), INK); }
            let Some(item) = p.at(i).or_else(|| using.map(|u| u.item)) else { continue };
            let at = &at.moved(0., if up || ready { -7. } else { 0. });
            pen.sprite_mid(self.art.item(item, &w.lore), *at, if using.is_some_and(|u| u.spent()) { DIM } else { WHITE });
            if let Some(work) = using {
                bar(pen, r(at.x + 3., at.bottom() - 5., at.w - 6., 3.), work.progress().min(1.), TEAL);
            } else { mark(pen, w.lore.charge[item as usize], at.right() - 9., at.bottom() - 9.); }

        }
        // Buttons sit on the strip's edge like tabs.
        let mut tab = |b: Bind, at: R| { let gw = bind_glyph(pen, ctx, s, b, 0., 0., false); if gw <= 40. { bind_glyph(pen, ctx, s, b, (at.x + (at.w - gw) / 2.).round(), at.y - KEYS_UP, true); } };
        for (b, at) in [Bind::Slot1, Bind::Slot2, Bind::Slot3, Bind::Slot4].into_iter().zip(belt(ctx)) { tab(b, at); }
        if p.weapons.len() > 1 || !p.weapons.is_empty() && p.weapon_in(p.weapon_hand()).is_none() { tab(Bind::NextWeapon, r(x, y + 8., 40., 24.)); }

        // The vessel, with the shape of what a full one makes behind the glass.
        pen.rect(l.ether, INK);
        pen.nine(Nine::Bar, l.ether, WHITE);
        pen.icon_mid(Icon::HeartEmpty, jar, [150, 150, 160, 110]);
        let from = pen.out.len();
        self.matter.vessel.draw(pen, jar);
        self.matter.loosen(pen, from, lean, 1.);
        // Deeper is darker.
        pen.cut_to(pen.sheet.fade_v_back, r(jar.x, jar.y + 6., jar.w, jar.h - 6.), [4, 30, 40, 150]);
        pen.rect(r(l.ether.x + 2., l.ether.y + 3., 1., l.ether.h - 8.), [255, 255, 255, 60]);

        // What it can be spent on, on a tab of its own.
        if !self.packing() { self.power_tab(ctx, w, s, pen, l.ether.right(), l.y - 14.); }

        if packed(ctx) { pen.rect(lamp_plate(ctx), fade(INK, 0.9)); }
        self.lantern(w, pen, l.lamp.0, l.lamp.1 + 33.);
        self.face(ctx, w, s, pen, l.face, l.zoom);
        self.matter.draw(pen);
    }

    /// Your own face, which finds things out about when you do.
    fn face(&self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen, at: R, k: f32) {
        let h = &self.hud;
        let towards = |(x, y): (f32, f32)| { let a = bearing(ctx, w, x, y); if a.sin().abs() < 0.45 && a.cos() > 0. { Mood::Wide } else if a.sin() < 0. { Mood::Left } else { Mood::Right } };
        let mood = if h.hurt < 0.45 { Mood::Hurt } else if h.hurt < 1.3 { towards(h.hurt_at) } else if h.grin < 1.4 { Mood::Grin }
            else if h.chase > 0.4 { if h.clock % 1.6 < 1. { Mood::Wide } else { towards(h.hunter) } }
            else { match h.clock % 9.2 { t if t < 0.12 || (4.1..4.22).contains(&t) => Mood::Blink, t if (2.2..3.1).contains(&t) => Mood::Left, t if (6.3..7.2).contains(&t) => Mood::Right, _ => Mood::Calm } };
        let last = w.player.lives <= 1;
        let sh = pen.sheet;
        let b = at.inset(3.);
        pen.rect(at.inset(-1.), INK);
        pen.nine(Nine::Well, at, WHITE);
        pen.clip = Some(b);
        pen.cut_to(sh.glow, b.inset(-10.), if h.chase > 0.4 { [170, 30, 34, 220] } else if last { [120, 34, 44, 170] } else { [130, 100, 66, 110] });
        let jolt = if s.shake && h.hurt < 0.18 { ((h.hurt * 90.).sin() * k).round() } else { 0. };
        let to = r(b.x + jolt, b.y, 24. * k, 24. * k);
        pen.cut_to(sh.portrait(w.delver as usize, mood), to, WHITE);
        if last { pen.cut_to(sh.blood, to, WHITE); }
        if h.hurt < 0.5 && s.flashes { pen.rect(b, fade([220, 30, 30, 255], 0.4 * (1. - h.hurt * 2.))); }
        pen.clip = None;
        pen.nine(Nine::Focus, at, if last { [255, 120, 110, 255] } else { [226, 206, 190, 255] });
    }

    /// The lamp by band, its oil, and how plainly you can be seen. (x, y) is the bottom left corner.
    fn lantern(&self, w: &World, pen: &mut Pen, x: f32, y: f32) {
        let (p, oil) = (&w.player, self.hud.oil);
        let band = w.band();
        pen.icon([Icon::Lamp0, Icon::Lamp1, Icon::Lamp2, Icon::Lamp3, Icon::Lamp4][band], x, y - 14.);
        let raising = p.lamp_up && p.raise < 1.;
        // Two panes gone out of the glass.
        if p.gear.cracked { for (dx, dy) in [(3., 4.), (4., 5.), (4., 6.), (5., 7.), (6., 6.), (5., 8.)] { pen.rect(r(x + dx, y - 14. + dy, 1., 1.), INK); } }
        let leaks = w.leaking();
        let name = if chart::dark(w) { "Smothered" } else if raising { "Raising" } else if leaks { "Leaking" } else { BANDS[band].name };
        pen.text(x + 14., y - 17., name, if leaks { ORANGE } else if band == 4 { DIM } else { PALE }, On::Shade);
        let b = r(x + 14., y - 7., 62., 7.);
        bar(pen, b, oil / OIL_MAX, if oil < 12. { RED } else if p.lamp_up && p.gear.fuel != gem_matter::Stuff::Oil { let [r, g, b] = w.lamp_wick().rgb.map(|c| (c.powf(0.45) * 230.) as u8); [r, g, b, 255] } else if p.lamp_up { ORANGE } else { [150, 96, 52, 255] });
        for k in &BANDS[..3] { pen.rect(r((b.x + 1. + 60. * k.at / OIL_MAX).round(), b.y + 1., 1., 5.), fade(INK, 0.8)); }
        if raising { pen.rect(r(b.x + 1., b.y + 5., (60. * p.raise).round(), 1.), WHITE); }
        // Nothing looks for anybody above ground.
        if w.is_above() { return; }
        let (eye, word, c) = watched_look(p.exposure, w.eyes_on_player());
        pen.icon(eye, x - 1., y - 28.);
        pen.text(x + 14., y - 28., word, c, On::Shade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eye_does_not_say_hidden_under_a_guards_gaze() {
        for light in [0., 0.4, 1.] {
            let (eye, word, _) = watched_look(light, true);
            assert!(eye == Icon::EyeOpen && word == "Seen", "{light}: {word}");
        }
        assert_eq!([0., 0.4, 1.].map(|light| watched_look(light, false).1), ["Hidden", "Half seen", "In plain sight"]);
    }

    /// The plate lay over the upper edge of the keys, and cut the heads off a 6 and a 7.
    #[test]
    fn the_lantern_hides_no_key_of_the_belt() {
        let sc = crate::tests::stage::scenes().into_iter().find(|s| s.name == "hud").unwrap();
        let ctx = crate::tests::ctx(&sc, 427., 240.);
        assert!(packed(&ctx));
        let (plate, belt) = (lamp_plate(&ctx), belt(&ctx));
        assert!(plate.x < belt[3].right(), "it stands over the belt");
        for at in belt { assert!(plate.bottom() <= at.y - KEYS_UP, "{plate:?} over the key of {at:?}"); }
    }
}
