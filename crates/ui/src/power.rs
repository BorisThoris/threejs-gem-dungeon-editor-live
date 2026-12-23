//! The power to hand, before it is paid for: its name, what it costs, and whether it would find anything where the player
//! looks. That is asked of the rules themselves (`World::foresee`), a few times a second.

use crate::draw::*;
use crate::hud::bind_glyph;
use crate::icons::Icon;
use crate::sheet::Nine;
use crate::ui::Ui;
use crate::*;
use gem_core::powers::Power;

/// Seconds between two askings.
const EVERY: f32 = 0.2;
/// What the rules said last.
#[derive(Default)]
pub struct Foresight { t: f32, of: Option<Power>, finds: bool }
impl Foresight {
    pub fn watch(&mut self, w: &World, dt: f32) {
        self.t -= dt;
        let p = w.player.craft.power;
        if self.t > 0. && self.of == Some(p) { return; }
        (self.t, self.of, self.finds) = (EVERY, Some(p), w.foresee().is_ok());
    }
    /// There is something there for it.
    pub fn finds(&self) -> bool { self.finds }
    /// And it can be paid for.
    pub fn ready(&self, w: &World) -> bool { self.finds && pays(w) }
}
pub fn pays(w: &World) -> bool { w.player.ether >= w.player.craft.power.cost() }
/// "16", or how far off that is.
pub fn cost(w: &World) -> String { let (n, of) = (w.player.ether, w.player.craft.power.cost()); if pays(w) { format!("{of:.0}") } else { format!("{:.0} of {of:.0}", n.floor()) } }

/// Where the tab begins and how long it is, when it ends at `right`.
pub(crate) fn tab_at(ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen, right: f32) -> (f32, f32) {
    let long = bind_glyph(pen, ctx, s, Bind::Power, 0., 0., false) + 4. + 9. + pen.width(&format!("{} {}", w.player.craft.power.name(), cost(w))) + if pays(w) { 17. } else { 4. };
    ((right - long).max(2.).round(), long)
}

impl Ui {
    /// On the strip's edge over the vessel, ending where that does: the button, the picture, the name and what it takes. A
    /// tick when it would find something, a cross when it would not, neither while there is too little to pay with.
    pub(crate) fn power_tab(&self, ctx: &Ctx, w: &World, s: &Settings, pen: &mut Pen, right: f32, y: f32) {
        let (ok, words) = (pays(w), format!("{} {}", w.player.craft.power.name(), cost(w)));
        let gw = bind_glyph(pen, ctx, s, Bind::Power, 0., 0., false);
        let tw = pen.width(&words);
        let (x, long) = tab_at(ctx, w, s, pen, right);
        pen.nine(Nine::Tag, r(x + gw + 1., y, long - gw - 1., 13.), WHITE);
        bind_glyph(pen, ctx, s, Bind::Power, x, y, true);
        let live = ok && self.power.finds();
        pen.icon_tint(strip::power_icon(w), x + gw + 4., y + 3., if live { WHITE } else { [150, 142, 156, 255] });
        pen.text(x + gw + 14., y + 3., &words, if live { PALE } else { DIM }, On::Shade);
        if ok { pen.icon(if live { Icon::Check } else { Icon::Cross }, x + gw + 19. + tw, y + 3.); }
    }
    /// Beside the crosshair, only while it would do something there.
    pub(crate) fn power_sight(&self, ctx: &Ctx, w: &World, pen: &mut Pen) {
        if self.power.ready(w) { pen.icon_tint(strip::power_icon(w), (ctx.w / 2.).round() + 26., (ctx.h / 2.).round() - 4., fade(WHITE, 0.85)); }
    }
}
