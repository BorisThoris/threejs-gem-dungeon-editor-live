//! Keyboard, mouse and pad, all turned into the same few intentions.

use crate::keys;
use gem_core::Input;
use gem_ui::{Bind, Device, PadKind, Press, Settings};
use gilrs::{Axis, Button, EventType, Gilrs};
use winit::keyboard::KeyCode;

/// Radians of turn: per count of mouse movement, per second of a full stick.
const MOUSE: f32 = 0.0022;
const STICK: (f32, f32) = (3.4, 2.1);
/// Seconds the right stick is held in before that is a mark and not the map.
const MARKS: f32 = 0.35;
/// Seconds a button of the belt is held before letting go of it throws what hangs there: anything shorter uses it. And how much
/// sooner one is shown what is coming, so that there is time to let go, or to take it back.
pub const THROWS: f32 = 0.35;
pub const SHOWS: f32 = 0.2;
pub const HOLDS: f32 = 0.22;

pub struct Hands {
    held: Vec<KeyCode>,
    /// Edges, cleared every frame.
    pub press: Press, pub shot: Input, /// Turn asked for since the last frame: right and up, in radians.
    look: (f32, f32), wheel: f32,
    pub mouse: Option<(f32, f32)>, mouse_held: [bool; 2],
    pub device: Device, /// The make of the pad that was last pressed, and that it has gone while it was the one in hand.
    pub pad_kind: PadKind, pub pad_lost: bool, running: bool, pub bow: bool, pub bow_left: bool, bow_focus: bool,
    pad: Option<Gilrs>, pad_stick: (f32, f32), pad_aim: (f32, f32), pad_run: bool, pad_running: bool, pad_power: bool, pad_repeat: f32, /// How long the right stick has been pressed in, until that has meant something.
    pad_r3: Option<f32>, /// The button of the belt that is down, and for how long.
    belt: Option<(u8, f32)>, /// For how long the satchel's button has been down, until that has meant something.
    pack: Option<f32>,
    throwing: Option<f32>, belt_choice: u8, /// Whether there is a world to do things in, and no menu before it.
    pub playing: bool,
    /// With fewer buttons: whether Use would bar the door ahead, and whether the next weapon, or the one before, is empty hands.
    pub bars: bool, pub empties: [bool; 2],
    /// Whether the player stands in the doorway they could bar; and for how much longer they are taken to want it barred once they are out.
    pub in_doorway: bool, bar_waits: f32,
    /// A short press changes weapon or opens the bag. A long press does neither.
    /// The left stick pressed in and let go does nothing by itself; held, it takes the satchel off or on.
    pad_l3: Option<f32>, pad_use: bool, pad_attack: bool, pad_offhand: bool, pad_guard: bool, offhand_cancelled: bool, pad_y: Option<f32>, pad_back: Option<f32>, quick: bool, heavy_down: bool, prepared: bool,
}

impl Hands {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Hands {
        Hands {
            held: vec![], press: Press::default(), shot: Input::default(), look: (0., 0.), wheel: 0., mouse: None, mouse_held: [false; 2], device: Device::Keyboard, pad_kind: PadKind::Xbox, pad_lost: false, running: false, bow: false, bow_left: false, bow_focus: false,
            pad: Gilrs::new().ok(), pad_stick: (0., 0.), pad_aim: (0., 0.), pad_run: false, pad_running: false, pad_power: false, pad_repeat: 0., pad_r3: None, belt: None, pack: None, throwing: None, belt_choice: 1, playing: false, bars: false, empties: [false; 2], in_doorway: false, bar_waits: 0., pad_l3: None, pad_use: false, pad_attack: false, pad_offhand: false, pad_guard: false, offhand_cancelled: false, pad_y: None, pad_back: None, quick: false, heavy_down: false, prepared: false,
        }
    }

    fn down(&self, s: &Settings, b: Bind) -> bool { let c = s.keys[b as usize]; self.held.iter().any(|k| keys::code(*k) == Some(c)) }

    pub fn key(&mut self, k: KeyCode, pressed: bool, repeat: bool, s: &Settings, listening: bool) {
        use KeyCode::*;
        let slot = |k| [Bind::Slot1, Bind::Slot2, Bind::Slot3, Bind::Slot4].iter().position(|b| keys::code(k) == Some(s.keys[*b as usize])).map(|n| n as u8 + 1);
        if !pressed { self.held.retain(|h| *h != k); if let Some(n) = slot(k) { self.belt_up(n); } if keys::code(k) == Some(s.keys[Bind::Inventory as usize]) { self.pack_up(); }
            if keys::code(k) == Some(s.keys[Bind::ThrowItem as usize]) { self.throw_up(); }
            return; }
        self.device = Device::Keyboard;
        let p = &mut self.press;
        if listening && !repeat && k != Escape { p.raw_key = keys::code(k); return; }
        if !self.held.contains(&k) { self.held.push(k); }
        // Menus: arrows and the movement keys, with the system's own key repeat.
        let is = |b: Bind| keys::code(k) == Some(s.keys[b as usize]);
        p.up |= k == ArrowUp || is(Bind::Up);
        p.down |= k == ArrowDown || is(Bind::Down);
        p.left |= k == ArrowLeft || is(Bind::Left);
        p.right |= k == ArrowRight || is(Bind::Right);
        p.digit = keys::digit(k).or(p.digit);
        if repeat { return; }
        p.accept |= matches!(k, Enter | NumpadEnter | Space) || is(Bind::Use);
        p.back |= matches!(k, Escape | Backspace);
        p.pause |= k == Escape;
        p.map |= matches!(k, Tab | KeyM) && keys::code(k).is_some_and(|code| !s.keys.contains(&code));
        let i = &mut self.shot;
        i.use_ |= is(Bind::Use);
        i.attack |= is(Bind::Attack);
        i.combat |= is(Bind::Guard);
        i.kick |= is(Bind::Kick);
        i.jump |= is(Bind::Jump);
        // Browsers reserve Ctrl+W. Keep the old crouch key available there with the default binding.
        let alternate = k == ControlRight || cfg!(target_arch = "wasm32") && k == KeyN;
        let free = keys::code(k).is_some_and(|code| !s.keys.contains(&code));
        i.low |= is(Bind::Low) || alternate && free && keys::code(ControlLeft) == Some(s.keys[Bind::Low as usize]);
        i.offhand |= is(Bind::Offhand);
        i.lamp |= is(Bind::Lamp);
        i.bar |= is(Bind::Bar);
        i.mark |= is(Bind::Mark);
        i.drop_key |= is(Bind::DropKey);
        i.next |= is(Bind::NextWeapon);
        i.power |= is(Bind::Power);
        i.heavy |= is(Bind::Heavy);
        i.throw_arm |= self.playing && is(Bind::Throw);
        self.quick |= is(Bind::Quick);
        if let Some(n) = slot(k) { self.press.belt_key = Some(n as usize - 1); self.belt_down(n); }
        if is(Bind::Inventory) { self.pack_down(); }
        if self.playing && let Some(n) = Bind::LOADOUT.into_iter().position(is) { self.shot.loadout = n as u8 + 1; }
        if self.playing && is(Bind::ThrowItem) { self.belt = None; self.throwing = Some(0.); }
        if is(Bind::Sprint) { self.running = !self.running; }
    }

    pub fn bow_focus(&self) -> bool { self.bow_focus }

    pub fn holds(&self, k: KeyCode) -> bool { self.held.contains(&k) }
    pub fn point(&mut self, x: f32, y: f32) { self.mouse = Some((x, y)); if self.device == Device::Pad { self.device = Device::Keyboard; } }
    /// 0 is the left button, 1 the right.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn click(&mut self, button: usize, down: bool) { self.click_here(button, down, true); }
    pub fn click_here(&mut self, button: usize, down: bool, play: bool) {
        self.device = Device::Keyboard;
        self.mouse_held[button] = down && play;
        if button == 0 { self.press.down_now |= down; self.press.up_now |= !down; self.press.held = down; }
        else { self.press.secondary_down |= down; self.press.secondary_up |= !down; self.press.secondary_held = down; }
        if down && play { if button == 0 { self.shot.attack = true } else { self.shot.combat = true } }
    }
    pub fn scroll(&mut self, by: f32) {
        self.press.scroll += by;
        self.wheel += by;
        if self.wheel >= 1. { self.shot.prev = true; self.wheel = 0.; }
        if self.wheel <= -1. { self.shot.next = true; self.wheel = 0.; }
    }
    /// The mouse moved this far while it was the player's head.
    pub fn turn(&mut self, dx: f32, dy: f32) { self.device = Device::Keyboard; self.look.0 += dx * MOUSE; self.look.1 -= dy * MOUSE; }

    pub fn let_go(&mut self) {
        self.held.clear();
        self.mouse_held = [false; 2];
        (self.press, self.shot) = (Press::default(), Input::default());
        (self.look, self.wheel) = ((0., 0.), 0.);
        (self.pad_stick, self.pad_aim, self.pad_repeat) = ((0., 0.), (0., 0.), 0.);
        self.pad_run = false; self.pad_power = false; self.pad_r3 = None; self.running = false; self.heavy_down = false; self.offhand_cancelled = false; self.puts_back();
    }

    /// A button on the pad goes down. The same table as `gem_ui::pad_button`, from the other side; no button waits for
    /// another, so whatever is held for running or aiming takes nothing away.
    fn pad_press(&mut self, b: Button) {
        let (p, i) = (&mut self.press, &mut self.shot);
        self.device = Device::Pad;
        match b {
            Button::South if self.pad_l3.take().is_some() => i.lamp = true,
            Button::East if self.pad_l3.take().is_some() => i.bar = true,
            Button::South => { i.jump = true; p.accept = true; }
            Button::East => { i.low = true; p.back = true; }
            Button::West if self.pad_l3.take().is_some() => i.throw_arm = true,
            Button::West => { i.use_ = true; self.pad_use = true; }
            Button::North if self.pad_l3.take().is_some() => p.map = true,
            Button::North => self.pad_y = Some(0.),
            Button::RightTrigger2 => { i.attack = true; self.pad_attack = true; }
            Button::LeftTrigger2 => if self.pad_l3.take().is_some() { i.drop_key = true; } else { i.offhand = true; self.pad_offhand = true; },
            Button::RightTrigger if self.pad_l3.take().is_some() => i.power = true,
            Button::RightTrigger => { i.combat = true; self.pad_guard = true; }
            Button::LeftThumb => self.pad_l3 = Some(0.),
            Button::RightThumb => self.pad_r3 = Some(0.),
            Button::Select => self.pad_back = Some(0.),
            Button::Start => p.pause = true,
            Button::DPadUp => { p.up = true; self.belt_down(1); }
            Button::DPadRight => { p.right = true; self.belt_down(2); }
            Button::DPadDown => { p.down = true; self.belt_down(3); }
            Button::DPadLeft => { p.left = true; self.belt_down(4); }
            _ => {}
        }
    }
    fn pad_release(&mut self, b: Button) {
        // A thumb that runs also presses the stick in by mistake, so letting go of it costs nothing.
        if b == Button::LeftThumb { self.pad_l3 = None; }
        if b == Button::RightThumb && self.pad_r3.take().is_some() { self.shot.kick = true; }
        if b == Button::West { self.pad_use = false; }
        if b == Button::RightTrigger2 { self.pad_attack = false; }
        if b == Button::LeftTrigger2 { self.pad_offhand = false; }
        if b == Button::RightTrigger { (self.pad_guard, self.pad_power) = (false, false); }
        if b == Button::North && self.pad_y.take().is_some_and(|t| t < HOLDS) { self.shot.next = true; }
        if b == Button::Select && self.pad_back.take().is_some_and(|t| t < HOLDS) { self.press.inventory = true; }
        if let Some(n) = [Button::DPadUp, Button::DPadRight, Button::DPadDown, Button::DPadLeft].iter().position(|q| *q == b) { self.belt_up(n as u8 + 1); }
    }

    // ------------------------------------------------------------ the belt
    /// A second button while one is down: the first has been let go of as far as anybody can tell.
    fn belt_down(&mut self, n: u8) { self.belt_choice = n; if self.throwing.is_some() { return; } if let Some((was, _)) = self.belt && was != n { self.belt_up(was); } self.belt = Some((n, 0.)); }
    /// Releasing the shortcut selects the item. A long press can offer it to
    /// another player when the game sees somebody in reach.
    fn belt_up(&mut self, n: u8) {
        if let Some((_, t)) = self.belt.take_if(|b| b.0 == n) {
            (self.shot.slot, self.shot.toss) = (n, t >= THROWS);
            self.press.belt_select = Some(n as usize - 1);
        }
    }
    /// What is up in the hand now, by its place on the belt, counted from 0.
    pub fn raised(&self) -> Option<usize> { if self.throwing.is_some() { return Some((self.belt_choice - 1) as usize); } self.belt.filter(|b| b.1 >= SHOWS).map(|b| b.0 as usize - 1) }
    pub fn throw_force(&self) -> u8 {
        self.throwing.map_or(0, |t| (gem_core::tuning::tossing::CHARGES_AT.iter().filter(|&&s| t >= s).count() + 1) as u8)
    }
    fn throw_up(&mut self) {
        let force = self.throw_force();
        if self.throwing.take().is_some() && self.playing { (self.shot.slot, self.shot.toss, self.shot.toss_force) = (self.belt_choice, true, force); }
    }
    /// Whatever is held is put back, and nothing comes of it: a menu is open, and its buttons are the same ones.
    pub fn puts_back(&mut self) {
        (self.belt, self.pack, self.pad_l3) = (None, None, None);
        self.throwing = None;
        self.pad_back = None;
        self.pad_y = None;
        self.pad_use = false;
        self.pad_attack = false;
        self.pad_running = false;
        self.pad_offhand = false;
        self.pad_guard = false;
        self.pad_power = false;
        self.quick = false;
        self.prepared = false;
        self.bow_focus = false;
    }
    /// Tap to open the inventory and hold to take off or put on the satchel. A pad has the left stick for the second action.
    fn pack_down(&mut self) { if self.playing { self.pack = Some(0.); } else { self.press.inventory = true; } }
    fn pack_up(&mut self) { if self.pack.take().is_some() { self.pack_does(false); } }
    fn pack_does(&mut self, held: bool) { if held { self.shot.bag = true; } else { self.press.inventory = true; } }
    /// The other hand, or the way out of anything, takes back what is up in this one, and does nothing else by it.
    fn thinks_better(&mut self) {
        if self.raised().is_none() || !(self.shot.kick || self.shot.offhand || self.shot.combat || self.press.back || self.press.pause) { return; }
        self.offhand_cancelled |= self.shot.offhand || self.shot.combat;
        self.puts_back();
        (self.shot.kick, self.press.back, self.press.pause) = (false, false, false);
        (self.shot.offhand, self.shot.combat) = (false, false);
        // On a pad that way out also bars doors.
        self.shot.bar &= self.device != Device::Pad;
    }

    /// What is still down: running, the power, and the stick that is a map when it is clicked and a mark when it is held.
    fn pad_holds(&mut self, run: bool, power: bool, stick: bool, dt: f32) {
        if run && !self.pad_run { self.pad_running = !self.pad_running; }
        self.pad_run = run;
        // Whatever it began as, it is over when it comes up.
        self.pad_power = power && (self.pad_power || self.shot.power);
        let Some(t) = self.pad_r3 else { return };
        if !stick { self.shot.kick = true; self.pad_r3 = None; }
        else if t + dt >= MARKS { self.shot.mark = true; self.pad_r3 = None; }
        else { self.pad_r3 = Some(t + dt); }
    }
    fn poll_pad(&mut self, dt: f32, deadzone: f32) {
        let Some(mut g) = self.pad.take() else { return };
        while let Some(e) = g.next_event() {
            if gem_ui::SHOP && matches!(e.event, EventType::ButtonPressed(..)) { let p = g.gamepad(e.id); self.pad_kind = PadKind::of(p.vendor_id(), p.name()); }
            match e.event { EventType::Disconnected if self.device == Device::Pad => self.pad_lost = true, EventType::ButtonPressed(b, _) => self.pad_press(b), EventType::ButtonReleased(b, _) => self.pad_release(b), EventType::Disconnected => self.puts_back(), EventType::AxisChanged(_, v, _) if v.abs() > 0.5 => self.device = Device::Pad, _ => {} }
        }
        // The pad in use is whichever is pushed hardest.
        (self.pad_stick, self.pad_aim) = ((0., 0.), (0., 0.));
        let (mut run, mut power, mut click) = (false, false, false);
        for (_, pad) in g.gamepads() {
            let stick = |x, y| { let (x, y) = (pad.value(x), -pad.value(y)); let l = x.hypot(y); if l <= deadzone { (0., 0.) } else { let k = ((l - deadzone) / (0.92 - deadzone)).min(1.) / l; (x * k, y * k) } };
            let (a, b) = (stick(Axis::LeftStickX, Axis::LeftStickY), stick(Axis::RightStickX, Axis::RightStickY));
            if a.0.hypot(a.1) > self.pad_stick.0.hypot(self.pad_stick.1) { self.pad_stick = a; }
            if b.0.hypot(b.1) > self.pad_aim.0.hypot(self.pad_aim.1) { self.pad_aim = b; }
            run |= pad.is_pressed(Button::LeftTrigger);
            power |= pad.is_pressed(Button::RightTrigger);
            click |= pad.is_pressed(Button::RightThumb);
        }
        self.pad = Some(g);
        self.pad_holds(run, power, click, dt);
        let p = &mut self.press;
        // A held stick walks a menu at a steady pace.
        let (x, y) = self.pad_stick;
        self.pad_repeat -= dt;
        if x.hypot(y) < 0.4 { self.pad_repeat = 0.; }
        else if self.pad_repeat <= 0. {
            self.pad_repeat = 0.18;
            if x.abs() > y.abs() { if x > 0. { p.right = true } else { p.left = true } } else if y > 0. { p.down = true } else { p.up = true }
        }
    }

    /// One button does for two where there is only one thing it can mean. The rules hear what the other button would have told them.
    fn fewer(&self, i: &mut Input) {
        // Both at once would put the planks up and take them down again.
        if self.bars && i.use_ { (i.use_, i.bar) = (false, true); }
        if i.next && self.empties[0] || i.prev && self.empties[1] { (i.next, i.prev, i.loadout) = (false, false, Bind::LOADOUT.len() as u8); }
    }

    /// Whoever asks for planks while they run through a doorway gets them as soon as they are out of it.
    fn bars_behind(&mut self, i: &mut Input, dt: f32) {
        if i.bar { self.bar_waits = if self.in_doorway { gem_core::tuning::BARS_WAITS } else { 0. }; return; }
        if self.bar_waits <= 0. { return; }
        self.bar_waits = if self.playing { self.bar_waits - dt } else { 0. };
        if self.bar_waits > 0. && !self.in_doorway { (i.bar, self.bar_waits) = (true, 0.); }
    }

    /// Everything the hands did since the last frame. Movement is relative to the view: x to the right, y backwards. The
    /// third part is how far the view turns, right and up.
    pub fn take(&mut self, dt: f32, s: &Settings) -> (Input, Press, (f32, f32)) {
        if self.press.back || self.press.pause { self.throwing = None; }
        if let Some(t) = &mut self.throwing { *t += dt.min(0.1); }
        if let Some(b) = &mut self.belt { b.1 += dt; }
        if let Some(t) = &mut self.pad_y { *t += dt; }
        if let Some(t) = &mut self.pad_l3 { *t += dt; if *t >= THROWS { self.pad_l3 = None; self.shot.bag = true; } }
        if let Some(t) = &mut self.pad_back {
            if *t < HOLDS && *t + dt >= HOLDS { self.quick = true; }
            *t += dt;
        }
        self.poll_pad(dt, s.pad_deadzone);
        let guard_held = match self.device {
            Device::Keyboard => self.mouse_held[1] || self.down(s, Bind::Guard),
            Device::Pad => self.pad_guard,
        };
        self.thinks_better();
        if let Some(t) = &mut self.pack { *t += dt; if *t >= THROWS { self.pack = None; self.pack_does(true); } }
        let offhand_held = match self.device {
            Device::Keyboard => self.down(s, Bind::Offhand),
            Device::Pad => self.pad_offhand,
        };
        let mut i = std::mem::take(&mut self.shot);
        let axis = |a, b| self.down(s, b) as u8 as f32 - self.down(s, a) as u8 as f32;
        (i.mx, i.my) = (axis(Bind::Left, Bind::Right), axis(Bind::Up, Bind::Down));
        let free = |k| self.held.contains(&k) && keys::code(k).is_some_and(|code| !s.keys.contains(&code));
        let arrow = |a, b| free(b) as u8 as f32 - free(a) as u8 as f32;
        if i.mx == 0. { i.mx = arrow(KeyCode::ArrowLeft, KeyCode::ArrowRight); }
        if i.my == 0. { i.my = arrow(KeyCode::ArrowUp, KeyCode::ArrowDown); }
        i.sprint = if s.toggle_sprint { self.running } else { self.down(s, Bind::Sprint) };
        let mut holds = (self.mouse_held[0] || self.down(s, Bind::Attack) || self.pad_attack, self.down(s, Bind::Heavy) || self.pad_y.is_some_and(|t| t >= HOLDS), self.down(s, Bind::Power) || self.pad_power);
        (i.attack, i.heavy, i.power) = (i.attack | holds.0, i.heavy | holds.1, i.power | holds.2);
        if self.device == Device::Pad {
            (i.mx, i.my) = self.pad_stick;
            i.sprint = if s.toggle_sprint { self.pad_running } else { self.pad_run };
            // Gentle near the middle for aiming, quick at the rim for turning round.
            let (x, y) = self.pad_aim;
            let bend = x.hypot(y).powf(1.4);
            self.look.0 += x * bend * STICK.0 * dt;
            self.look.1 -= y * bend * STICK.1 * dt;
        }
        i.use_held = match self.device {
            Device::Keyboard => self.down(s, Bind::Use),
            Device::Pad => self.pad_use,
        };
        if std::mem::take(&mut self.quick) && matches!(s.quick, 1..=6 | 8..=19) { i.bench = s.quick; }
        if i.heavy && !self.heavy_down && self.bow && s.toggle_heavy { self.prepared = !self.prepared; }
        self.heavy_down = i.heavy;
        if !self.bow || !s.toggle_heavy || i.kick || i.next || i.prev || self.press.pause || self.press.inventory { self.prepared = false; }
        if self.bow && s.toggle_heavy { (i.heavy, holds.1) = (self.prepared, self.prepared); }
        if i.mx == 0. && i.my == 0. { self.running = false; }
        if self.offhand_cancelled { i.offhand = false; }
        else { i.offhand |= offhand_held; }
        i.offhand_draw = i.offhand;
        let offhand = offhand_held && !self.offhand_cancelled;
        let guard = guard_held && !self.offhand_cancelled;
        self.offhand_cancelled &= offhand_held || guard_held;
        // Guard by itself can still draw the bow. Once used to aim, that
        // press stays separate until it is released, even after the shaft goes.
        let drawing = i.heavy || if self.bow_left { i.offhand } else { i.attack };
        self.bow_focus = self.bow && guard && (drawing || self.bow_focus);
        let defend = guard && !self.bow_focus;
        let alternate = defend || i.combat && !self.bow_focus;
        if alternate { i.attack = false; }
        i.combat = alternate || i.attack;
        if s.simple { self.fewer(&mut i); }
        self.bars_behind(&mut i, dt);
        let p = Press { offhand, quick_move: self.holds(KeyCode::ShiftLeft) || self.holds(KeyCode::ShiftRight),
            blow: holds.0 && !alternate, combat: defend || holds.0 && !alternate, heavy: holds.1, power: holds.2, ..self.press };
        self.press = Press { held: p.held, secondary_held: p.secondary_held, ..Press::default() };
        let (x, y) = std::mem::take(&mut self.look);
        let k = s.sensitivity * if self.bow_focus && drawing { 0.78 } else { 1. };
        (i, p, (x * k, if s.invert_y { -y * k } else { y * k }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_ui::{PadButton, pad_button};

    /// What a control came to, whichever hands it came from.
    fn did(b: Bind, i: &Input, p: &Press) -> bool {
        match b {
            Bind::Up => i.my < 0., Bind::Down => i.my > 0., Bind::Left => i.mx < 0., Bind::Right => i.mx > 0., Bind::Sprint => i.sprint, Bind::Use => i.use_, Bind::Attack => i.attack, Bind::Offhand => i.offhand, Bind::Kick => i.kick, Bind::Lamp => i.lamp, Bind::Bar => i.bar,
            Bind::Mark => i.mark, Bind::DropKey => i.drop_key, Bind::Inventory => p.inventory, Bind::Slot1 => i.slot == 1 && i.toss_force == 0, Bind::Slot2 => i.slot == 2 && i.toss_force == 0, Bind::Slot3 => i.slot == 3 && i.toss_force == 0, Bind::Slot4 => i.slot == 4 && i.toss_force == 0, Bind::NextWeapon => i.next, Bind::Power => i.power, Bind::Heavy => i.heavy, Bind::Quick => i.bench != 0, Bind::Throw => i.throw_arm, Bind::ThrowItem => i.toss_force > 0, Bind::Jump => i.jump, Bind::Low => i.low, Bind::Guard => i.combat && !i.attack,
            Bind::LeftWeapon => i.loadout == 1, Bind::BackWeapon => i.loadout == 2, Bind::RightWeapon => i.loadout == 3, Bind::Sheath => i.loadout == 4,
        }
    }
    /// It, and nothing else but what is held anyway.
    fn only(b: Bind, held: &[Bind], i: &Input, p: &Press, on: &str) { for o in Bind::ALL { assert_eq!(did(o, i, p), o == b || held.contains(&o), "{on}: {b:?} and {o:?}"); } }
    fn hands() -> Hands { let mut h = Hands::new(); h.pad = None; h }
    #[test]
    fn focus_loss_clears_the_unread_frame() {
        let mut h = hands();
        h.click(0, true); h.turn(12., -3.); h.scroll(0.75);
        h.shot.kick = true; h.pack = Some(0.);
        h.pad_aim = (0.8, 0.6);
        h.let_go();
        h.scroll(0.5);
        let (i, p, look) = h.take(0.01, &settings());
        assert!(!i.attack && !i.prev && !p.held && !p.down_now && !i.kick && h.pack.is_none());
        assert_eq!(look, (0., 0.));
        h.device = Device::Pad;
        assert_eq!(h.take(0.01, &settings()).2, (0., 0.));
    }
    fn on_belt(b: Bind) -> bool { matches!(b, Bind::Slot1 | Bind::Slot2 | Bind::Slot3 | Bind::Slot4) }
    /// The third place of the belt, by key and by pad.
    #[test]
    fn a_belt_shortcut_selects_whichever_hands_it_is() {
        let s = settings();
        let key = keys::key(s.keys[Bind::Slot3 as usize]).unwrap();
        for hand in 0..2 { for (held, comes) in [(0.05, false), (0.3, false), (0.4, true)] {
            let mut h = hands();
            match hand { 0 => h.key(key, true, false, &s, false), _ => h.pad_press(Button::DPadDown) }
            let i = h.take(held, &s).0;
            assert_eq!((i.slot, h.raised()), (0, (held > SHOWS).then_some(2)), "nothing is done while it is down: {hand}");
            match hand { 0 => h.key(key, false, false, &s, false), _ => h.pad_release(Button::DPadDown) }
            let (i, p, _) = h.take(0.01, &s);
            assert_eq!((i.slot, i.toss, h.raised(), p.belt_select), (3, comes, None, Some(2)), "{hand}, held for {held}");
            assert_eq!(h.take(0.01, &s).0.slot, 0, "once");
        } }
        // The other hand's button takes it back, or the way out, and then letting go does nothing. Neither does the other hand.
        for hand in 0..3 {
            let mut h = hands();
            match hand { 0 | 1 => h.key(key, true, false, &s, false), _ => h.pad_press(Button::DPadDown) }
            h.take(0.4, &s);
            assert_eq!(h.raised(), Some(2));
            match hand {
                0 => h.click(1, true), 1 => h.key(KeyCode::Escape, true, false, &s, false), _ => h.pad_press(Button::LeftTrigger2),
            }
            let (i, p, _) = h.take(0.01, &s);
            assert_eq!((h.raised(), i.kick, p.pause, p.back), (None, false, false, false), "{hand}");
            assert!(!i.offhand, "putting the item back does not swing");
            match hand { 0 | 1 => h.key(key, false, false, &s, false), _ => h.pad_release(Button::DPadDown) }
            let i = h.take(0.01, &s).0;
            assert_eq!((i.slot, i.toss), (0, false), "{hand}");
        }
        // A menu that opens meanwhile has it put back.
        let mut h = hands();
        h.key(key, true, false, &s, false);
        h.take(0.5, &s);
        h.puts_back();
        h.key(key, false, false, &s, false);
        assert_eq!(h.take(0.01, &s).0.slot, 0);
    }
    #[test]
    fn the_satchels_button_has_a_tap_and_a_hold_and_in_a_menu_neither() {
        let s = settings();
        let key = keys::key(s.keys[Bind::Inventory as usize]).unwrap();
        // By key both are on the one button. On a pad the window is a tap on Back, which held is the bench's quick turn, and the satchel comes off
        // while the left stick is held in, which let go of sooner does nothing.
        for (hand, long, comes) in [(None, false, [0, 1, 0, 0]), (None, true, [1, 0, 0, 0]), (Some(Button::Select), false, [0, 1, 0, 0]), (Some(Button::Select), true, [0, 0, 0, 1]), (Some(Button::LeftThumb), false, [0, 0, 0, 0]), (Some(Button::LeftThumb), true, [1, 0, 0, 0])] {
            let mut h = hands();
            h.playing = true;
            match hand { Some(b) => h.pad_press(b), None => h.key(key, true, false, &s, false) }
            let mut came = [0; 4];
            let mut frame = |h: &mut Hands, dt| { let (i, p, _) = h.take(dt, &s); for (n, does) in [i.bag, p.inventory, i.drop_key, i.bench > 0].into_iter().enumerate() { came[n] += does as u32; } };
            for _ in 0..if long { 30 } else { 5 } { frame(&mut h, 0.02); }
            match hand { Some(b) => h.pad_release(b), None => h.key(key, false, false, &s, false) }
            for _ in 0..5 { frame(&mut h, 0.02); }
            assert_eq!(came, comes, "satchel, window, key, bench: {hand:?}, held {long}");
        }
        let mut h = hands();
        h.key(key, true, false, &s, false);
        assert!(h.take(0.02, &s).1.inventory, "it closes the window at once");
    }
    #[test]
    fn a_lone_click_of_the_left_stick_drops_nothing() {
        let s = settings();
        let mut h = hands();
        h.playing = true;
        h.pad_press(Button::LeftThumb);
        h.take(0.05, &s);
        h.pad_release(Button::LeftThumb);
        // Long enough for a stick still held in to take the satchel off.
        for _ in 0..30 {
            let i = h.take(0.02, &s).0;
            assert!(!i.drop_key && !i.bag && !i.kick, "a click and nothing with it");
        }
        h.pad_press(Button::LeftThumb);
        h.pad_press(Button::LeftTrigger2);
        let i = h.take(0.02, &s).0;
        assert!(i.drop_key && !i.kick && !i.offhand, "with the left trigger it drops, and that hand does not strike");
        h.pad_release(Button::LeftTrigger2);
        h.pad_release(Button::LeftThumb);
        for _ in 0..30 { let i = h.take(0.02, &s).0; assert!(!i.drop_key && !i.bag, "once"); }
    }
    fn settings() -> Settings { let mut s = Settings::default(); keys::fill(&mut s.keys); s }

    #[test]
    fn the_belt_throw_key_taps_and_charges_a_selected_item() {
        let s = settings();
        let mut h = hands();
        h.playing = true;
        let key = |b: Bind| keys::key(s.keys[b as usize]).unwrap();
        let g = key(Bind::ThrowItem);
        h.key(g, true, false, &s, false);
        h.key(g, false, false, &s, false);
        let (i, _, _) = h.take(0.01, &s);
        assert!(i.toss && i.slot == 1 && i.toss_force == 1 && !i.mark);
        h.key(g, true, false, &s, false);
        let three = key(Bind::Slot3);
        h.key(three, true, false, &s, false);
        h.key(three, false, false, &s, false);
        for _ in 0..15 { assert_eq!(h.take(0.1, &s).0.slot, 0); }
        assert_eq!(h.raised(), Some(2));
        h.key(g, false, false, &s, false);
        let (i, _, _) = h.take(0.01, &s);
        assert!(i.toss && i.slot == 3 && i.toss_force == 3);
    }

    #[test]
    fn every_bind_has_a_key_of_its_own_running_or_not() {
        let s = settings();
        for run in [false, true] { for b in Bind::ALL {
            let mut h = hands();
            let key = |b: Bind| keys::key(s.keys[b as usize]).expect("a key");
            if run { h.key(key(Bind::Sprint), true, false, &s, false); h.take(0.01, &s); }
            if b == Bind::Throw || b.keyboard_only() { h.playing = true; }
            h.key(key(b), true, false, &s, false);
            // The belt answers when it is let go of.
            if on_belt(b) || b == Bind::ThrowItem { h.key(key(b), false, false, &s, false); }
            let (i, p, _) = h.take(0.01, &s);
            only(b, if run { &[Bind::Sprint] } else { &[] }, &i, &p, "keys");
        } }
    }
    /// By key, by pad and by the wheel, wherever one stands. When it is on, each button still does what it did where there is nothing to spare.
    #[test]
    fn the_smaller_scheme_changes_nothing_while_it_is_off() {
        let key = |b: Bind| keys::key(settings().keys[b as usize]).unwrap();
        let taps: [(&str, &dyn Fn(&mut Hands)); 8] = [
            ("E", &|h| h.key(key(Bind::Use), true, false, &settings(), false)), ("X", &|h| h.pad_press(Button::West)),
            ("T", &|h| h.key(key(Bind::NextWeapon), true, false, &settings(), false)), ("Y", &|h| { h.pad_press(Button::North); h.pad_release(Button::North); }),
            ("wheel down", &|h| h.scroll(-1.)), ("wheel up", &|h| h.scroll(1.)),
            ("B", &|h| h.key(key(Bind::Bar), true, false, &settings(), false)), ("H", &|h| h.key(key(Bind::Sheath), true, false, &settings(), false)),
        ];
        // Use, bar, next, the one before, and the weapons put away.
        let came = |simple: bool, there: bool, tap: &dyn Fn(&mut Hands)| {
            let mut h = hands();
            (h.playing, h.bars, h.empties) = (true, there, [there; 2]);
            tap(&mut h);
            let i = h.take(0.01, &Settings { simple, ..settings() }).0;
            [i.use_, i.bar, i.next, i.prev, i.loadout == 4]
        };
        let one = |n: usize| std::array::from_fn::<bool, 5, _>(|k| k == n);
        for ((name, tap), (off, on)) in taps.into_iter().zip([(0, 1), (0, 1), (2, 4), (2, 4), (2, 4), (3, 4), (1, 1), (4, 4)]) {
            for there in [false, true] { assert_eq!(came(false, there, tap), one(off), "{name}, off, there {there}"); }
            assert_eq!(came(true, false, tap), one(off), "{name}, on, with nothing to spare");
            assert_eq!(came(true, true, tap), one(on), "{name}, on");
        }
    }

    #[test]
    fn planks_asked_for_in_a_doorway_go_up_behind_whoever_runs_on() {
        let s = settings();
        let press = |h: &mut Hands| h.key(keys::key(s.keys[Bind::Bar as usize]).unwrap(), true, false, &s, false);
        let mut h = hands();
        (h.playing, h.in_doorway) = (true, true);
        press(&mut h);
        assert!(h.take(0.1, &s).0.bar && !h.take(0.1, &s).0.bar, "it is asked once, and is told to step out");
        h.in_doorway = false;
        assert!(h.take(0.1, &s).0.bar && !h.take(0.1, &s).0.bar, "and once more outside");
        h.in_doorway = true;
        press(&mut h);
        for _ in 0..20 { h.take(0.1, &s); }
        h.in_doorway = false;
        assert!(!h.take(0.1, &s).0.bar, "whoever stays there has thought better of it");
    }

    #[test]
    fn a_hold_does_not_also_tap_and_quick_cannot_force_a_bite() {
        let mut h = hands();
        let mut s = settings();
        h.pad_press(Button::North);
        h.pad_press(Button::Select);
        let (i, _, _) = h.take(HOLDS, &s);
        assert!(i.heavy && i.bench == s.quick);
        let (i, _, _) = h.take(HOLDS, &s);
        assert!(i.heavy && i.bench == 0);
        h.pad_release(Button::North);
        h.pad_release(Button::Select);
        let (i, p, _) = h.take(0.01, &s);
        assert!(!i.next && !i.heavy && !p.inventory);
        s.quick = 7;
        h.quick = true;
        assert_eq!(h.take(0.01, &s).0.bench, 0);
        h.bow = true;
        s.toggle_heavy = true;
        for on in [true, false] {
            h.pad_press(Button::North);
            assert_eq!(h.take(HOLDS, &s).0.heavy, on);
            h.pad_release(Button::North);
            assert_eq!(h.take(0.01, &s).0.heavy, on);
            h.key(KeyCode::Tab, true, false, &s, false);
            let (i, p, _) = h.take(0.01, &s);
            assert!(p.map && i.heavy == on);
            h.key(KeyCode::Tab, true, true, &s, false);
            assert!(!h.take(0.01, &s).1.map);
            h.key(KeyCode::Tab, false, false, &s, false);
        }
    }

    #[test]
    fn a_right_click_in_the_satchel_cannot_become_a_shove() {
        let s = settings();
        let mut h = hands();
        h.click_here(1, true, false);
        let (i, p, _) = h.take(0.01, &s);
        assert!(p.secondary_down && p.secondary_held && !i.combat);
        assert!(!h.take(0.05, &s).0.combat, "still holding it after the satchel closed");
        h.click_here(1, false, true);
        let (i, p, _) = h.take(0.01, &s);
        assert!(p.secondary_up && !p.secondary_held && !i.combat);
    }

    #[test]
    fn the_right_mouse_button_and_offhand_key_send_separate_inputs() {
        let s = settings();
        let mut h = hands();
        h.click(1, true);
        let (i, p, _) = h.take(0.01, &s);
        assert!(i.combat && p.combat && !i.attack && !i.offhand);
        h.click(1, false);
        let key = keys::key(s.keys[Bind::Offhand as usize]).unwrap();
        h.key(key, true, false, &s, false);
        let (i, p, _) = h.take(0.01, &s);
        assert!(i.offhand && i.offhand_draw && p.offhand && !i.combat);
    }

    #[test]
    fn guard_catches_on_a_tap_and_commits_on_a_hold_on_each_device() {
        use gem_core::{Act, Mode, Weapon, World, minds::Move, wield::{Hand, Support}};
        let s = settings();
        let mut world = World::lab(5);
        world.mobs.clear();
        assert!(world.equip_in(Hand::Right, Weapon::Sword).is_empty());
        for _ in 0..55 { world.step(&Input::default()); }
        for device in [Device::Keyboard, Device::Pad] {
            let press = |h: &mut Hands, down| match device {
                Device::Keyboard => h.key(KeyCode::KeyU, down, false, &s, false),
                Device::Pad => if down { h.pad_press(Button::RightTrigger); } else { h.pad_release(Button::RightTrigger); },
            };
            for (heeds, shield) in [(false, false), (true, false), (true, true)] {
                let mut w = world.clone();
                let mut h = hands();
                if shield {
                    w.lab_shield(None);
                    assert!(w.ready_support(Hand::Left, Support::Shield).is_empty());
                }
                press(&mut h, true);
                if !heeds { press(&mut h, false); }
                let (i, p, _) = h.take(1. / 60., &s);
                assert!(i.combat && !i.attack && !i.offhand && !i.power);
                assert_eq!(p.combat, heeds, "{device:?}");
                w.step(&i);
                assert_eq!(w.player.act == Act::Parry, !shield, "{device:?}");
                if !heeds {
                    let me = (w.player.x, w.player.y);
                    let id = w.lab_guard(me.0, me.1 - 1.3, false);
                    for _ in 0..5 { w.step(&Input::default()); }
                    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
                    m.face = std::f32::consts::FRAC_PI_2;
                    m.wits.by = Move::Blow;
                    m.set(Mode::Windup);
                    // It has stood drawn back for long: a blow that begins and falls in one step has not got its arm up yet.
                    (m.t, m.since) = (9., 9.);
                    w.events.clear();
                    w.step(&Input::default());
                    assert!(w.events.iter().any(|e| e.parry() == Some((0, Hand::Right, Weapon::Sword))), "{device:?}");
                    w.step(&Input { attack: true, combat: true, ..Input::default() });
                    assert!(w.player.arms.quick && w.player.act == Act::Attack, "{device:?}");
                } else {
                    let mut swings = 0;
                    for _ in 0..80 {
                        w.events.clear();
                        w.step(&h.take(1. / 60., &s).0);
                        swings += w.events.iter().filter(|e| e.kind == gem_core::Ev::Swing).count();
                    }
                    assert_eq!(swings, usize::from(!shield), "{device:?}, shield {shield}");
                    if shield { assert!(w.player.gear.raise > 0.); }
                }
            }
        }
    }

    #[test]
    fn bow_focus_releases_on_the_draw_button_in_either_hand() {
        let s = settings();
        for pad in [false, true] {
            for left in [false, true] {
                let mut h = hands();
                h.bow = true;
                h.bow_left = left;
                let guard = |h: &mut Hands, down| {
                    if !pad { h.click(1, down); }
                    else if down { h.pad_press(Button::RightTrigger); }
                    else { h.pad_release(Button::RightTrigger); }
                };
                let draw = |h: &mut Hands, down| {
                    if pad {
                        let b = if left { Button::LeftTrigger2 } else { Button::RightTrigger2 };
                        if down { h.pad_press(b); } else { h.pad_release(b); }
                    } else if left {
                        let key = keys::key(s.keys[Bind::Offhand as usize]).unwrap();
                        h.key(key, down, false, &s, false);
                    } else { h.click(0, down); }
                };
                draw(&mut h, true);
                let (i, _, _) = h.take(1. / 60., &s);
                assert_eq!((i.attack, i.offhand, h.bow_focus()), (!left, left, false));
                guard(&mut h, true);
                let (i, _, _) = h.take(1. / 60., &s);
                assert_eq!((i.attack, i.offhand, h.bow_focus()), (!left, left, true));
                draw(&mut h, false);
                let (i, p, _) = h.take(1. / 60., &s);
                assert!(!i.attack && !i.offhand && !i.combat && !i.heavy && h.bow_focus());
                assert!(!p.combat, "held steps must not draw another arrow while Guard is down");
                guard(&mut h, false);
                h.take(1. / 60., &s);
                assert!(!h.bow_focus());
                guard(&mut h, true);
                let (i, _, _) = h.take(1. / 60., &s);
                assert!(i.combat && !i.attack && !h.bow_focus(), "Guard alone is still a draw");
            }
        }
    }

    /// Pressed and let go within one picture it is a blow and nothing is held; kept down it is both, whichever hand it is. So is the power.
    #[test]
    fn a_tap_is_not_held() {
        let s = settings();
        let key = keys::key(s.keys[Bind::Attack as usize]);
        for hand in 0..3 { for tap in [true, false] {
            let mut h = hands();
            let does = |h: &mut Hands, down: bool| match (hand, key) { (0, _) => h.click(0, down), (1, Some(k)) => h.key(k, down, false, &s, false), _ => if down { h.pad_press(Button::RightTrigger2) } else { h.pad_release(Button::RightTrigger2) } };
            does(&mut h, true);
            if tap { does(&mut h, false); }
            let (i, p, _) = h.take(0.03, &s);
            assert_eq!((i.attack, p.blow), (true, !tap), "{hand}");
            let (i, p, _) = h.take(0.03, &s);
            assert_eq!((i.attack, p.blow), (!tap, !tap), "{hand}");
        } }
        let key = keys::key(s.keys[Bind::Power as usize]).expect("a key for the power");
        for pad in [false, true] { for tap in [true, false] {
            let mut h = hands();
            if pad { h.pad_press(Button::LeftThumb); h.pad_press(Button::RightTrigger); if tap { h.pad_release(Button::RightTrigger); } h.pad_holds(false, !tap, false, 0.03); }
            else { h.key(key, true, false, &s, false); if tap { h.key(key, false, false, &s, false); } }
            for was in [true, !tap] { let (i, p, _) = h.take(0.03, &s); assert_eq!((i.power, p.power), (was, !tap), "pad {pad}"); }
        } }
    }
    #[test]
    fn interact_has_one_press_and_stays_held_until_release() {
        let s = settings();
        let key = keys::key(s.keys[Bind::Use as usize]).unwrap();
        for device in [Device::Keyboard, Device::Pad] {
            let mut h = hands();
            let does = |h: &mut Hands, down| match device {
                Device::Keyboard => h.key(key, down, false, &s, false),
                _ => if down { h.pad_press(Button::West); } else { h.pad_release(Button::West); },
            };
            does(&mut h, true);
            let first = h.take(0.01, &s).0;
            let held = h.take(0.01, &s).0;
            assert!(first.use_ && first.use_held && !held.use_ && held.use_held, "{device:?}");
            does(&mut h, false);
            assert!(!h.take(0.01, &s).0.use_held);
        }
        let mut h = hands();
        h.pad_press(Button::LeftThumb);
        h.pad_press(Button::West);
        let throw = h.take(0.01, &s).0;
        assert!(throw.throw_arm && !throw.use_ && !throw.use_held);
    }

    /// With the run button down as well, which used to turn the power into a mark.
    #[test]
    fn every_bind_is_on_the_pad_running_or_not() {
        let s = settings();
        for run in [false, true] { for b in Bind::ALL.into_iter().filter(|b| !b.keyboard_only()) {
            let mut h = hands();
            h.device = Device::Pad;
            h.pad_holds(run, false, false, 0.01);
            let button = match pad_button(b) {
                PadButton::A | PadButton::LeftClickA => Button::South, PadButton::B | PadButton::LeftClickB => Button::East, PadButton::X | PadButton::LeftClickX => Button::West, PadButton::Y | PadButton::YHold => Button::North, PadButton::Rb | PadButton::LeftClickRb => Button::RightTrigger, PadButton::Lt | PadButton::LeftClickLt => Button::LeftTrigger2, PadButton::Rt => Button::RightTrigger2,
                PadButton::Up => Button::DPadUp, PadButton::Right => Button::DPadRight, PadButton::Down => Button::DPadDown, PadButton::Left => Button::DPadLeft, PadButton::Start => Button::Start, PadButton::Back | PadButton::BackHold => Button::Select,
                PadButton::LeftClick => Button::LeftThumb, PadButton::RightClick | PadButton::RightHold => Button::RightThumb,
                PadButton::Lb => { h.pad_holds(true, false, false, 0.01); let (i, p, _) = h.take(0.01, &s); only(b, &[], &i, &p, "pad"); continue; }
                PadButton::LeftStick => { h.pad_stick = match b { Bind::Up => (0., -1.), Bind::Down => (0., 1.), Bind::Left => (-1., 0.), _ => (1., 0.) }; let (i, p, _) = h.take(0.01, &s); only(b, if run { &[Bind::Sprint] } else { &[] }, &i, &p, "pad"); continue; }
            };
            if matches!(pad_button(b), PadButton::LeftClickLt | PadButton::LeftClickA | PadButton::LeftClickB | PadButton::LeftClickRb | PadButton::LeftClickX) { h.pad_press(Button::LeftThumb); }
            h.pad_press(button);
            if on_belt(b) || matches!(b, Bind::NextWeapon | Bind::Inventory | Bind::DropKey | Bind::Kick) { h.pad_release(button); }
            let hold = pad_button(b) == PadButton::RightHold;
            for _ in 0..if hold { 40 } else { 1 } { h.pad_holds(run, b == Bind::Power, hold, 0.01); }
            let (i, p, _) = h.take(if matches!(b, Bind::Heavy | Bind::Quick) { HOLDS } else { 0.01 }, &s);
            only(b, if run { &[Bind::Sprint] } else { &[] }, &i, &p, "pad");
            assert!(!p.map, "{b:?} opens the map");
        } }
        // The right stick gives a kick on release. The map has its own chord.
        let mut h = hands();
        h.pad_press(Button::RightThumb);
        h.pad_holds(false, false, true, 0.1);
        assert!(!h.press.map);
        h.pad_holds(false, false, false, 0.1);
        let (i, p, _) = h.take(0.01, &s);
        assert!(i.kick && !i.mark && !p.map);
        h.pad_press(Button::LeftThumb);
        h.pad_press(Button::North);
        h.pad_release(Button::North);
        h.pad_release(Button::LeftThumb);
        let (i, p, _) = h.take(0.01, &s);
        assert!(p.map && !i.next && !i.drop_key);
        // And the power is held as long as its button is.
        h.pad_press(Button::LeftThumb);
        h.pad_press(Button::RightTrigger);
        for _ in 0..50 { h.pad_holds(true, true, false, 0.01); let i = h.take(0.01, &s).0; assert!(i.power && i.sprint && !i.mark); }
        h.pad_holds(true, false, false, 0.01);
        assert!(!h.take(0.01, &s).0.power);
    }
}
