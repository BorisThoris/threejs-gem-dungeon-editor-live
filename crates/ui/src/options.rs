//! Options: one list, one line of plain words about whatever is lit.

use crate::draw::*;
use crate::hud::{MOUSE, bar, keycap, pad_button, pad_glyph, pad_width};
use crate::icons::Icon;
use crate::nav::Id;
use crate::sheet::Nine;
use crate::ui::{Screen, Ui};
use crate::*;

const KEYS: Id = 100;
const RESET: Id = 200;
const ROW: f32 = 17.;

impl Bind {
    /// What the options call it.
    pub fn name(self) -> &'static str {
        ["Walk forward", "Walk back", "Walk left", "Walk right", "Run", "Interact: hold for big weapons", "Right hand: attack, or use item", "Kick", "Raise or lower the lantern", "Bar a door", "Mark this room", "Drop: a key, or gear in use", "Satchel: open, or hold to put on", "Belt, first", "Belt, second", "Belt, third", "Belt, fourth", "Next weapon", "Work ether: hold to change power", "Heavy move: also draws a bow", "Quick action: see Arms and runes", "Left hand: attack", "Throw held weapon", "Jump or grab rope", "Crouch or slide", "Guard: parry, or hold for special", "Throw belt item: hold for force", "Draw or stow left weapon", "Draw or stow back weapon", "Draw or stow right weapon", "Stow weapons"][self as usize]
    }
    /// The same in a sentence, without what is said of how it is used.
    pub fn called(self) -> &'static str { self.name().split(':').next().unwrap_or_default() }
}

#[derive(Clone, Copy, PartialEq)]
enum Row { Head(&'static str), Slide(Id), Switch(Id), Scale, Wounds, Quality, Key(usize), Reset, Sharp, Prefer, Rate, Mouse(usize), Words }
const ROWS: [Row; 67] = [
    Row::Head("Sound"), Row::Slide(0), Row::Slide(1), Row::Words, Row::Switch(2),
    Row::Head("Sight"), Row::Switch(14), Row::Slide(10), Row::Switch(11), Row::Switch(27), Row::Switch(15), Row::Switch(3), Row::Switch(4), Row::Switch(5), Row::Scale, Row::Switch(7),
    Row::Sharp, Row::Quality, Row::Prefer, Row::Rate,
    Row::Head("Hands"), Row::Slide(12), Row::Switch(13), Row::Switch(8), Row::Switch(9), Row::Switch(24), Row::Slide(25), Row::Switch(26),
    Row::Head("Harm"), Row::Wounds,
    Row::Head("Keys"), Row::Mouse(0), Row::Mouse(1), Row::Key(0), Row::Key(1), Row::Key(2), Row::Key(3), Row::Key(4), Row::Key(5), Row::Key(6), Row::Key(Bind::Guard as usize), Row::Key(7), Row::Key(8), Row::Key(9), Row::Key(10), Row::Key(11), Row::Key(12), Row::Key(13), Row::Key(14), Row::Key(15), Row::Key(16), Row::Key(17), Row::Key(18), Row::Key(19), Row::Key(20), Row::Key(21), Row::Key(22), Row::Key(23), Row::Key(24), Row::Key(Bind::ThrowItem as usize),
    Row::Key(Bind::LeftWeapon as usize), Row::Key(Bind::BackWeapon as usize), Row::Key(Bind::RightWeapon as usize), Row::Key(Bind::Sheath as usize),
    Row::Switch(22), Row::Switch(23),
    Row::Reset,
];
/// Name, and what it does, by id.
const WORDS: [(&str, &str); 28] = [
    ("Volume", "Everything you hear."),
    ("Music", "What plays under the dark."),
    ("Captions", "Writes out the sounds that matter, and where they came from."),
    ("Screen shake", "The room jumps when something heavy lands."),
    ("Flashes", "Off keeps every light steady, including the red when you are hunted."),
    ("High contrast", "Black panels, bright words, plain edges."),
    ("Interface size", "Larger readouts and menus, in whole pixels."),
    ("Full screen", "Fills the monitor."),
    ("Running is a switch", "Press once to run, again to walk. Off means hold."),
    ("Touch controls", "Shows the stick and buttons even with keys or a pad to hand."),
    ("Field of view", "How much you see at once. Wider makes far things smaller."),
    ("Head bob", "The view rocks with each step, leans as you sidestep and widens as you run."),
    ("Look speed", "How fast the view turns, by mouse, stick or finger."),
    ("Look upside down", "Up looks down, and down looks up."),
    ("Reduced motion", "Pictures fade instead of pouring. What is spilt, and the bar below, hold still."),
    ("Blow marks", "The crosshair tells armour from flesh, and shows a limb giving way."),
    ("Wounds", "What a blow leaves behind. Light passes soon and never costs a life. Full lasts."),
    ("Picture", "Automatic draws less when frames come late. Rules and light that warns stay the same."),
    ("Speech", "What is said, to read: over the head of whoever says it, below, or not at all."),
    ("Sharpness", "Native draws every pixel of the screen, Retro in big ones. Automatic: as sharp as runs smoothly."),
    ("Prefer", "What Automatic keeps to. Smooth: all the screen can show. Sharp: every pixel."),
    ("Frame rate", "Screen is even and never torn. A number is a limit. Unlimited may tear and runs hot."),
    ("Bow draw is a switch", "Use Heavy once to draw, again to loose. Off means hold."),
    ("Help with aim", "On bends the aim of pad and touch a little towards a foe. Off leaves it where you point."),
    ("Left-handed touch", "Put combat on the left and movement on the right."),
    ("Stick dead zone", "Raise it to stop drift or lower it for smaller stick movements."),
    ("Fewer buttons", "Interact also bars the door you face. Next weapon ends on empty hands. The old ones still work."),
    ("Eyes", "You blink, a helmet has a rim, and dust, wet and frost get in your eyes. Off keeps the view clear."),
];
/// What the smaller set of buttons does without. Those buttons go on working, and only their rows are not shown.
const SPARED: [Bind; 2] = [Bind::Bar, Bind::Sheath];
fn spared(row: &Row) -> bool { matches!(row, Row::Key(i) if SPARED.contains(&Bind::ALL[*i])) }

/// What a button of the mouse is called, and what it does. These two lines only tell: neither can be changed.
fn mouse_words(i: usize) -> (&'static str, &'static str) {
    (["Left mouse button", "Right mouse button"][i], MOUSE[i].1.called())
}

/// Where a key ends, from the right: they stand in a column, but clear of the button beside them.
fn beside(p: crate::hud::PadButton) -> f32 { (pad_width(p) + 5.).max(24.) }

impl Ui {
    pub(crate) fn options(&mut self, ctx: &Ctx, s: &mut Settings, pen: &mut Pen, acts: &mut Vec<Action>) {
        if ctx.world.is_some() { self.scrim(ctx, pen, 0.6); } else { pen.night(ctx.w, ctx.h); }
        let was = s.clone();
        let busy = self.listen.is_some();
        self.take_key(ctx, s);
        let mut room = self.window(ctx, pen, 400., 330., "Options");
        // A row is as tall as a finger needs; what stands in it keeps its own height, in the middle.
        let (bh, row_h) = (self.thumb(ctx, ROW), self.thumb(ctx, ROW));
        let foot = room.foot(25.);
        let view = r(room.x, room.y, room.w - 6., room.h - 3.);
        let height = |row: &Row| match row { Row::Head(_) => 20., Row::Reset => bh + 11., _ => row_h };
        // In a browser the page says when to draw.
        let simple = s.simple;
        let rows = || ROWS.iter().filter(|r| (ctx.can_exit || **r != Row::Rate) && !(simple && spared(r)));
        let full: f32 = rows().map(height).sum::<f32>() + 4.;
        let off = self.scrolled(ctx, view, full);
        pen.clip = Some(view.moved(0., pen.dy));
        let mut y = view.y - off;
        let mut about = String::new();
        for row in rows() {
            let at = r(view.x, y, view.w, height(row));
            y += at.h;
            let shown = at.bottom() > view.y && at.y < view.bottom();
            let right = r(at.x + (at.w * 0.52).round(), at.y + ((at.h - ROW) / 2.).floor(), at.w - (at.w * 0.52).round() - 14., ROW);
            // Lights a row, writes its name, and says whether it was pressed or pushed.
            let begin = |ui: &mut Ui, pen: &mut Pen, id: Id, name: &str, slides: bool| {
                let hit = if slides { ui.nav.slider(id, at, Some(view)) } else { ui.nav.item(id, at, Some(view)) };
                if hit.on { pen.rect(at, [232, 176, 74, 34]); pen.rect(r(at.x, at.y, 2., at.h), GOLD); pen.icon(Icon::ArrowR, at.x + 5., right.y + 5.); }
                if shown { pen.line(r(at.x + 14., at.y, right.x - at.x - 16., at.h), Al::Left, name, if hit.on { PALE } else { TEXT }, On::Shade); }
                hit
            };
            match *row {
                Row::Head(name) => if shown { pen.line(at.moved(4., 3.), Al::Left, name, GOLD, On::Shade); let w = pen.width(name); pen.rect(r(at.x + w + 12., at.y + 13., at.w - w - 18., 1.), fade(GOLD, 0.3)); },
                Row::Mouse(i) => if shown {
                    let (name, does) = mouse_words(i);
                    pen.line(r(at.x + 14., at.y, right.x - at.x - 16., at.h), Al::Left, name, TEXT, On::Shade);
                    pen.icon(MOUSE[i].0, right.right() - 9., right.y + 3.);
                    pen.line(r(right.x, right.y, right.w - 14., right.h), Al::Right, does, DIM, On::Shade);
                },
                Row::Slide(id) => {
                    let hit = begin(self, pen, id, WORDS[id as usize].0, true);
                    let track = r(right.x, right.y + 5., right.w - 30., 7.);
                    // The value, its ends, and how many notches lie between.
                    let (v, lo, hi, most) = match id { 0 => (&mut s.volume, 0., 1., 20), 1 => (&mut s.music, 0., 1., 20), 10 => (&mut s.fov, 70., 110., 8), 25 => (&mut s.pad_deadzone, 0., 0.50, 25), _ => (&mut s.sensitivity, 0.2, 3., 28) };
                    let was = ((*v - lo) / (hi - lo) * most as f32).round() as i32;
                    let mut n = was + hit.by;
                    if hit.held && let Some(p) = ctx.press.pointer && self.nav.from.0 >= track.x - 8. { n = ((p.0 - track.x) / track.w * most as f32).round() as i32; }
                    let n = n.clamp(0, most);
                    let k = n as f32 / most as f32;
                    if hit.by != 0 { self.nav.sounds.push(0); }
                    if n != was { *v = ((lo + (hi - lo) * k) * 100.).round() / 100.; }
                    let v = *v;
                    if hit.on { about.push_str(WORDS[id as usize].1); }
                    if !shown { continue; }
                    bar(pen, track, k, if hit.on { GOLD } else { [168, 126, 66, 255] });
                    let kx = (track.x + 1. + (track.w - 2.) * k).round();
                    pen.rect(r(kx - 2., track.y - 2., 5., 11.), INK);
                    pen.rect(r(kx - 1., track.y - 1., 3., 9.), if hit.on { PALE } else { TEXT });
                    pen.line(r(right.right() - 26., right.y, 26., right.h), Al::Right, &match id { 10 => format!("{v:.0}"), 12 => format!("{v:.1}×"), 25 => format!("{:.0}%", v * 100.), _ => format!("{}%", n * 5) }, TEXT, On::Shade);
                }
                Row::Switch(id) => {
                    let hit = begin(self, pen, id, WORDS[id as usize].0, true);
                    let v = match id { 2 => &mut s.captions, 3 => &mut s.shake, 4 => &mut s.flashes, 5 => &mut s.high_contrast, 7 => &mut s.fullscreen, 8 => &mut s.toggle_sprint, 11 => &mut s.bob, 14 => &mut s.calm, 15 => &mut s.marks, 13 => &mut s.invert_y, 22 => &mut s.toggle_heavy, 23 => &mut s.assist, 24 => &mut s.left_touch, 26 => &mut s.simple, 27 => &mut s.eyes, _ => &mut s.touch_controls };
                    if hit.go || (hit.by > 0 && !*v) || (hit.by < 0 && *v) { *v = !*v; self.nav.sounds.push(1); }
                    let v = *v;
                    if hit.on { about.push_str(WORDS[id as usize].1); }
                    if !shown { continue; }
                    let b = r(right.right() - 26., right.y + 3., 26., 11.);
                    pen.nine(Nine::Well, b, WHITE);
                    // The knob moves as well as lighting, and the word says it a third time.
                    pen.nine(if v { Nine::ButtonOn } else { Nine::Button }, r(if v { b.x + 13. } else { b.x + 1. }, b.y, 12., 11.), WHITE);
                    pen.line(r(b.x - 30., right.y, 25., right.h), Al::Right, if v { "On" } else { "Off" }, if v { PALE } else { DIM }, On::Shade);
                }
                Row::Scale => {
                    let hit = begin(self, pen, 6, WORDS[6].0, true);
                    if hit.go { s.ui_scale = 3 - s.ui_scale.clamp(1, 2); self.nav.sounds.push(1); }
                    if hit.by != 0 { s.ui_scale = (s.ui_scale as i32 + hit.by).clamp(1, 2) as u32; self.nav.sounds.push(0); }
                    if hit.on { about.push_str(WORDS[6].1); }
                    if !shown { continue; }
                    pen.line(right, Al::Right, if s.ui_scale > 1 { "Large" } else { "Normal" }, TEXT, On::Shade);
                    if hit.on { let w = pen.width(if s.ui_scale > 1 { "Large" } else { "Normal" }); pen.icon(if s.ui_scale > 1 { Icon::ArrowL } else { Icon::ArrowR }, right.right() - w - 9., right.y + 5.); }
                }
                Row::Words => {
                    let hit = begin(self, pen, 18, WORDS[18].0, true);
                    let at = if !s.subtitles { 2 } else { !s.over_heads as i32 };
                    let to = if hit.go { (at + 1) % 3 } else { (at + hit.by).clamp(0, 2) };
                    if to != at { (s.subtitles, s.over_heads) = (to < 2, to != 1); self.nav.sounds.push(hit.go as u8); }
                    if hit.on { about.push_str(WORDS[18].1); }
                    if !shown { continue; }
                    let word = ["Over heads", "Below", "Off"][to as usize];
                    pen.line(r(right.x, right.y, right.w - 9., right.h), Al::Right, word, TEXT, On::Shade);
                    if hit.on && to > 0 { pen.icon(Icon::ArrowL, right.right() - pen.width(word) - 18., right.y + 5.); }
                    if hit.on && to < 2 { pen.icon(Icon::ArrowR, right.right() - 5., right.y + 5.); }
                }
                Row::Wounds => {
                    use gem_core::wounds::Bites;
                    let hit = begin(self, pen, 16, WORDS[16].0, true);
                    let at = s.wounds as i32;
                    // A press goes round; a push stops at the ends.
                    let to = if hit.go { (at + 1) % 3 } else { (at + hit.by).clamp(0, 2) };
                    if to != at { s.wounds = Bites::ALL[to as usize]; self.nav.sounds.push(hit.go as u8); }
                    if hit.on { about.push_str(WORDS[16].1); }
                    if !shown { continue; }
                    let word = s.wounds.word();
                    pen.line(r(right.x, right.y, right.w - 9., right.h), Al::Right, word, TEXT, On::Shade);
                    if hit.on && to > 0 { pen.icon(Icon::ArrowL, right.right() - pen.width(word) - 18., right.y + 5.); }
                    if hit.on && to < 2 { pen.icon(Icon::ArrowR, right.right() - 5., right.y + 5.); }
                }
                Row::Quality | Row::Sharp | Row::Prefer | Row::Rate => {
                    let (id, names, v) = match row { Row::Sharp => (19, &SHARP[..], &mut s.sharp), Row::Prefer => (20, &PREFER[..], &mut s.prefer), Row::Rate => (21, &RATE[..], &mut s.rate), _ => (17, &QUALITY[..], &mut s.quality) };
                    let hit = begin(self, pen, id, WORDS[id as usize].0, true);
                    let n = names.len() as u32;
                    // Pressed, it goes round, so that a finger comes to all of them.
                    if hit.go { *v = (*v + 1) % n; self.nav.sounds.push(1); }
                    if hit.by != 0 { *v = (*v as i32 + hit.by).clamp(0, n as i32 - 1) as u32; self.nav.sounds.push(0); }
                    if hit.on { about.push_str(WORDS[id as usize].1); }
                    if !shown { continue; }
                    let mut name = names[(*v).min(n - 1) as usize].to_string();
                    // What it comes to in this window.
                    if id == 19 && self.drawn.0 > 0 { name = format!("{name}, {} × {}", self.drawn.0, self.drawn.1); }
                    pen.line(right, Al::Right, &name, TEXT, On::Shade);
                    if hit.on { let w = pen.width(&name); pen.icon(if *v + 1 < n { Icon::ArrowR } else { Icon::ArrowL }, right.right() - w - 9., right.y + 5.); }
                }
                Row::Key(i) => {
                    let b = Bind::ALL[i];
                    let hit = begin(self, pen, KEYS + i as Id, b.name(), false);
                    if self.accept(hit, true) { self.listen = Some(i); self.swapped.clear(); }
                    let waiting = self.listen == Some(i);
                    if hit.on { about.push_str(if waiting { if ctx.device == Device::Pad { "Press the key you want. Your way back keeps the old one." } else { "Press the key you want. Esc keeps the old one." } } else if ctx.device == Device::Pad { "Only the key changes. The buttons of a pad stay as they are." } else { "Pick this, then press a key. A key already in use trades places." }); }
                    if !shown { continue; }
                    let p = pad_button(b);
                    let px = right.right() - pad_width(p);
                    if !b.keyboard_only() { pad_glyph(pen, px, right.y + 3., p); }
                    if waiting { if ctx.time % 0.8 < 0.55 { pen.line(r(right.x, right.y, right.w - beside(p), right.h), Al::Right, "press a key", ORANGE, On::Shade); } continue; }
                    let name = (ctx.key_name)(s.keys[i]);
                    let name = if name.is_empty() { "none" } else { &name };
                    let w = (pen.width(name) + 8.).max(13.);
                    keycap(pen, right.right() - beside(p) - w, right.y + 2., name);
                }
                Row::Reset => {
                    let b = r((at.x + (at.w - 150.) / 2.).round(), at.y + 6., 150., bh);
                    // The shell knows its own key codes: zeroes ask it for the layout it shipped with.
                    if self.button(pen, RESET, b, "Put the keys back", true) { s.keys = [0; Bind::ALL.len()]; self.swapped = "Keys are as they came.".into(); }
                }
            }
        }
        pen.clip = None;
        self.scrollbar(pen, view, full);
        pen.rect(r(foot.x, foot.y, foot.w, 1.), fade(GOLD, 0.25));
        let line = if self.swapped.is_empty() { &about } else { &self.swapped };
        pen.para(r(foot.x, foot.y + 4., foot.w, 21.), Al::Mid, line, DIM, On::Shade);
        self.end_window(pen);
        if *s != was { acts.push(Action::SettingsChanged); }
        if self.footer(ctx, pen, "Change", "Back") && !busy { debug_assert_eq!(self.top(), Screen::Options); self.close(); }
    }

    fn take_key(&mut self, ctx: &Ctx, s: &mut Settings) {
        let Some(i) = self.listen else { return };
        if let Some(k) = ctx.press.raw_key {
            let old = s.keys[i];
            if let Some(j) = s.keys.iter().position(|&o| o == k && k != 0).filter(|&j| j != i) {
                s.keys[j] = old;
                self.swapped = format!("{} now has {}.", Bind::ALL[j].called(), (ctx.key_name)(old));
            }
            s.keys[i] = k;
            self.nav.sounds.push(1);
            self.listen = None;
        } else if ctx.press.back { self.listen = None; self.nav.sounds.push(2); }
    }
}

#[cfg(test)]
#[test]
fn a_key_stands_clear_of_the_button_beside_it() { for b in Bind::ALL { assert!(beside(pad_button(b)) >= pad_width(pad_button(b)) + 5., "{b:?}"); } }
#[cfg(test)]
#[test]
fn the_mouse_buttons_are_listed_with_the_keys() {
    let keys = ROWS.iter().position(|r| *r == Row::Head("Keys")).unwrap();
    assert!(ROWS[keys + 1] == Row::Mouse(0) && ROWS[keys + 2] == Row::Mouse(1) && matches!(ROWS[keys + 3], Row::Key(_)));
    assert_eq!([0, 1].map(|i| (MOUSE[i].0, mouse_words(i))), [(Icon::MouseL, ("Left mouse button", "Right hand")), (Icon::MouseR, ("Right mouse button", "Guard"))]);
}
#[cfg(test)]
#[test]
fn fewer_buttons_hide_the_two_rows_they_spare() {
    let hidden: Vec<Bind> = ROWS.iter().filter(|r| spared(r)).map(|r| if let Row::Key(i) = r { Bind::ALL[*i] } else { unreachable!() }).collect();
    assert_eq!(hidden, SPARED);
}
