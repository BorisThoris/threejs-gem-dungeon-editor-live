//! Keyboard, mouse, pad and touch, all turned into the same few intentions.

use crate::keys;
use gem_core::Input;
use gem_ui::Touch;
use gem_ui::{Bind, Device, Press, Settings, Ui};
use gilrs::{Axis, Button, EventType, Gilrs};
use winit::keyboard::KeyCode;

/// Radians of turn: per count of mouse movement, per interface pixel of a dragged finger, per second of a full stick.
const MOUSE: f32 = 0.0022;
const FINGER: f32 = 0.0075;
const STICK: (f32, f32) = (3.4, 2.1);
/// How far a thumb travels for full speed, in interface pixels.
const STICK_REACH: f32 = 30.;
/// A finger on the glass: where it landed, and where it is.
#[derive(Clone, Copy)]
pub struct Finger { pub id: u64, pub from: (f32, f32), pub at: (f32, f32), /// The control it took hold of, once the interface has been asked.
    pub on: Option<Touch>, pub fresh: bool, /// Where it was when it last turned the view.
    pub last: (f32, f32) }

pub struct Hands {
    held: Vec<KeyCode>,
    /// Edges, cleared every frame.
    pub press: Press, pub shot: Input, /// Turn asked for since the last frame: right and up, in radians.
    look: (f32, f32), wheel: f32,
    pub mouse: Option<(f32, f32)>, mouse_held: [bool; 2],
    pub fingers: Vec<Finger>, pub touch: Input, /// The inspector's buttons that were pressed, until the shell hands them on.
    pub tools: Vec<gem_ui::Tool>,
    pub device: Device, running: bool,
    pad: Option<Gilrs>, pad_stick: (f32, f32), pad_aim: (f32, f32), pad_run: bool, pad_power: bool, pad_repeat: f32,
}

impl Hands {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Hands {
        Hands {
            held: vec![], press: Press::default(), shot: Input::default(), look: (0., 0.), wheel: 0., mouse: None, mouse_held: [false; 2], fingers: vec![], touch: Input::default(), tools: vec![], device: Device::Keyboard, running: false,
            pad: Gilrs::new().ok(), pad_stick: (0., 0.), pad_aim: (0., 0.), pad_run: false, pad_power: false, pad_repeat: 0.,
        }
    }

    fn down(&self, s: &Settings, b: Bind) -> bool { let c = s.keys[b as usize]; self.held.iter().any(|k| keys::code(*k) == Some(c)) }

    pub fn key(&mut self, k: KeyCode, pressed: bool, repeat: bool, s: &Settings, listening: bool) {
        use KeyCode::*;
        if !pressed { self.held.retain(|h| *h != k); return; }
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
        p.map |= matches!(k, Tab | KeyM);
        p.inventory |= is(Bind::Inventory);
        let i = &mut self.shot;
        i.use_ |= is(Bind::Use);
        i.attack |= is(Bind::Attack);
        i.shove |= is(Bind::Shove);
        i.lamp |= is(Bind::Lamp);
        i.bar |= is(Bind::Bar);
        i.mark |= is(Bind::Mark);
        i.drop_key |= is(Bind::DropKey);
        i.next |= is(Bind::NextWeapon);
        i.power |= is(Bind::Power);
        for (n, b) in [Bind::Slot1, Bind::Slot2, Bind::Slot3, Bind::Slot4].into_iter().enumerate() { if is(b) { i.slot = n as u8 + 1; } }
        if is(Bind::Sprint) { self.running = !self.running; }
    }

    pub fn holds(&self, k: KeyCode) -> bool { self.held.contains(&k) }
    pub fn point(&mut self, x: f32, y: f32) { self.mouse = Some((x, y)); if self.device == Device::Pad { self.device = Device::Keyboard; } }
    /// 0 is the left button, 1 the right.
    pub fn click(&mut self, button: usize, down: bool) {
        self.device = Device::Keyboard;
        self.mouse_held[button] = down;
        if button == 0 { self.press.down_now |= down; self.press.up_now |= !down; self.press.held = down; }
        if down { if button == 0 { self.shot.attack = true } else { self.shot.shove = true } }
    }
    pub fn scroll(&mut self, by: f32) {
        self.press.scroll += by;
        self.wheel += by;
        if self.wheel >= 1. { self.shot.prev = true; self.wheel = 0.; }
        if self.wheel <= -1. { self.shot.next = true; self.wheel = 0.; }
    }
    /// The mouse moved this far while it was the player's head.
    pub fn turn(&mut self, dx: f32, dy: f32) { self.device = Device::Keyboard; self.look.0 += dx * MOUSE; self.look.1 -= dy * MOUSE; }

    pub fn finger(&mut self, id: u64, x: f32, y: f32, phase: winit::event::TouchPhase) {
        use winit::event::TouchPhase::*;
        self.device = Device::Touch;
        self.mouse = Some((x, y));
        match phase {
            Started => { self.fingers.push(Finger { id, from: (x, y), at: (x, y), on: None, fresh: true, last: (x, y) }); self.press.down_now = true; self.press.held = true; }
            Moved => for f in self.fingers.iter_mut().filter(|f| f.id == id) { f.at = (x, y); },
            Ended | Cancelled => { self.fingers.retain(|f| f.id != id); self.press.up_now = true; self.press.held = !self.fingers.is_empty(); }
        }
    }

    /// Turns fingers on the overlay's stick and buttons into input. `k` takes window pixels to interface pixels.
    pub fn read_fingers(&mut self, ui: &mut Ui, k: (f32, f32)) {
        if self.device != Device::Touch { return; }
        let mut t = Input::default();
        let (mut lit, mut stick) = (vec![], None);
        for f in &mut self.fingers {
            let (from, at) = ((f.from.0 * k.0, f.from.1 * k.1), (f.at.0 * k.0, f.at.1 * k.1));
            if f.fresh {
                f.fresh = false;
                f.on = ui.touch_at(from.0, from.1);
                let p = &mut self.press;
                match f.on {
                    Some(Touch::Use) => t.use_ = true, Some(Touch::Shove) => t.shove = true, Some(Touch::Lamp) => t.lamp = true, Some(Touch::Bar) => t.bar = true, Some(Touch::Next) => t.next = true, Some(Touch::Slot(n)) => t.slot = n + 1,
                    Some(Touch::Run) => self.running = !self.running,
                    Some(Touch::Pause) => p.pause = true, Some(Touch::Map) => p.map = true, Some(Touch::Bag) => p.inventory = true, Some(Touch::Tool(t)) => self.tools.push(t),
                    _ => {}
                }
            }
            match f.on {
                Some(Touch::Stick) => {
                    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                    let l = dx.hypot(dy);
                    if l > 3. { let g = (l / STICK_REACH).min(1.) / l; (t.mx, t.my) = (dx * g, dy * g); }
                    stick = Some((from, at));
                }
                // The trigger finger may aim as well.
                Some(b @ (Touch::Look | Touch::Attack)) => {
                    self.look.0 += (f.at.0 - f.last.0) * k.0 * FINGER;
                    self.look.1 -= (f.at.1 - f.last.1) * k.1 * FINGER;
                    f.last = f.at;
                    if b == Touch::Attack { t.attack = true; lit.push(b); }
                }
                Some(b) => { t.power |= b == Touch::Power; lit.push(b); }
                None => {}
            }
        }
        t.sprint = self.running;
        if self.running { lit.push(Touch::Run); }
        ui.touch_held(&lit);
        ui.touch_stick(stick);
        self.touch = t;
    }

    pub fn let_go(&mut self) { self.held.clear(); self.fingers.clear(); self.mouse_held = [false; 2]; self.press.held = false; self.pad_stick = (0., 0.); self.pad_run = false; self.pad_power = false; self.running = false; }

    fn poll_pad(&mut self, dt: f32) {
        let Some(g) = &mut self.pad else { return };
        let (p, i) = (&mut self.press, &mut self.shot);
        while let Some(e) = g.next_event() {
            let EventType::ButtonPressed(b, _) = e.event else { if let EventType::AxisChanged(_, v, _) = e.event { if v.abs() > 0.5 { self.device = Device::Pad; } } continue };
            self.device = Device::Pad;
            match b {
                Button::South => { i.use_ = true; p.accept = true; }
                Button::East => { i.bar = true; p.back = true; }
                Button::West => i.lamp = true,
                Button::North => i.next = true,
                Button::RightTrigger2 => i.attack = true,
                Button::LeftTrigger2 => i.shove = true,
                Button::RightTrigger => if self.pad_run { i.mark = true } else { i.power = true },
                Button::LeftThumb => i.drop_key = true,
                Button::RightThumb => p.map = true,
                Button::Select => p.inventory = true,
                Button::Start => p.pause = true,
                Button::DPadUp => { p.up = true; i.slot = 1; }
                Button::DPadRight => { p.right = true; i.slot = 2; }
                Button::DPadDown => { p.down = true; i.slot = 3; }
                Button::DPadLeft => { p.left = true; i.slot = 4; }
                _ => {}
            }
        }
        // The pad in use is whichever is pushed hardest.
        (self.pad_stick, self.pad_aim, self.pad_run) = ((0., 0.), (0., 0.), false);
        let mut power = false;
        for (_, pad) in g.gamepads() {
            let stick = |x, y| { let (x, y) = (pad.value(x), -pad.value(y)); let l = x.hypot(y); if l < 0.22 { (0., 0.) } else { let k = ((l - 0.22) / 0.7).min(1.) / l; (x * k, y * k) } };
            let (a, b) = (stick(Axis::LeftStickX, Axis::LeftStickY), stick(Axis::RightStickX, Axis::RightStickY));
            if a.0.hypot(a.1) > self.pad_stick.0.hypot(self.pad_stick.1) { self.pad_stick = a; }
            if b.0.hypot(b.1) > self.pad_aim.0.hypot(self.pad_aim.1) { self.pad_aim = b; }
            self.pad_run |= pad.is_pressed(Button::LeftTrigger);
            // Whatever it began as, it is over when it comes up.
            power |= pad.is_pressed(Button::RightTrigger);
        }
        self.pad_power = power && (self.pad_power || i.power);
        // A held stick walks a menu at a steady pace.
        let (x, y) = self.pad_stick;
        self.pad_repeat -= dt;
        if x.hypot(y) < 0.4 { self.pad_repeat = 0.; }
        else if self.pad_repeat <= 0. {
            self.pad_repeat = 0.18;
            if x.abs() > y.abs() { if x > 0. { p.right = true } else { p.left = true } } else if y > 0. { p.down = true } else { p.up = true }
        }
    }

    /// Everything the hands did since the last frame. Movement is relative to the view: x to the right, y backwards. The
    /// third part is how far the view turns, right and up.
    pub fn take(&mut self, dt: f32, s: &Settings) -> (Input, Press, (f32, f32)) {
        self.poll_pad(dt);
        let mut i = std::mem::take(&mut self.shot);
        let axis = |a, b| self.down(s, b) as u8 as f32 - self.down(s, a) as u8 as f32;
        (i.mx, i.my) = (axis(Bind::Left, Bind::Right), axis(Bind::Up, Bind::Down));
        let arrow = |a: KeyCode, b: KeyCode| self.held.contains(&b) as u8 as f32 - self.held.contains(&a) as u8 as f32;
        if i.mx == 0. { i.mx = arrow(KeyCode::ArrowLeft, KeyCode::ArrowRight); }
        if i.my == 0. { i.my = arrow(KeyCode::ArrowUp, KeyCode::ArrowDown); }
        i.sprint = if s.toggle_sprint { self.running } else { self.down(s, Bind::Sprint) };
        i.attack |= self.mouse_held[0];
        i.power |= self.down(s, Bind::Power) || self.pad_power;
        match self.device {
            Device::Pad => {
                (i.mx, i.my) = self.pad_stick;
                i.sprint = self.pad_run;
                // Gentle near the middle for aiming, quick at the rim for turning round.
                let (x, y) = self.pad_aim;
                let bend = x.hypot(y).powf(1.4);
                self.look.0 += x * bend * STICK.0 * dt;
                self.look.1 -= y * bend * STICK.1 * dt;
            }
            Device::Touch => {
                let t = std::mem::take(&mut self.touch);
                i = Input { attack: t.attack, shove: t.shove, use_: t.use_, lamp: t.lamp, bar: t.bar, next: t.next, slot: t.slot, mx: t.mx, my: t.my, sprint: t.sprint, power: t.power, ..i };
            }
            Device::Keyboard => {}
        }
        if i.mx == 0. && i.my == 0. && self.device != Device::Touch { self.running = false; }
        let p = self.press;
        self.press = Press { held: p.held, ..Press::default() };
        let (x, y) = std::mem::take(&mut self.look);
        let k = s.sensitivity;
        (i, p, (x * k, if s.invert_y { -y * k } else { y * k }))
    }
}
