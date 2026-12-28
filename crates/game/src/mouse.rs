//! The mouse as a head. On the web the shell asks for it here and not through winit, which takes the system's accelerated
//! movement and adds up the browser's batches: Chrome on Windows slips false jumps into both, off to one side and back.

/// Lets movement through, except a jump far out of line with what came before it that nothing carries on.
#[derive(Default)]
pub struct Steady { usual: f32, doubt: Option<(f32, f32)> }

/// Pixels in one event before it can be doubted, and how many times the usual it must be.
const JUMP: f32 = 150.;
const ODD: f32 = 8.;

impl Steady {
    pub fn take(&mut self, dx: f32, dy: f32) -> (f32, f32) {
        let far = dx.hypot(dy);
        if let Some((x, y)) = self.doubt.take() {
            // A real flick goes on the way it began. A false jump stops, or comes straight back.
            if x * dx + y * dy > 0. && far * ODD > x.hypot(y) { self.usual = far; return (x + dx, y + dy); }
            if far > JUMP { return (0., 0.); }
        } else if far > JUMP && far > ODD * (self.usual + 4.) { self.doubt = Some((dx, dy)); return (0., 0.); }
        self.usual += (far - self.usual) * 0.3;
        (dx, dy)
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Steady;
    use std::cell::{Cell, RefCell};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};

    thread_local! { static MOVED: Cell<(f32, f32)> = const { Cell::new((0., 0.)) }; static STEADY: RefCell<Steady> = RefCell::default(); }

    fn locked() -> bool { web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.pointer_lock_element().is_some()) }

    /// Starts hearing the mouse. Once, for the life of the page.
    pub fn listen() {
        let Some(w) = web_sys::window() else { return };
        if let Some(canvas) = w.document().and_then(|d| d.get_element_by_id("game")) {
            let menu = Closure::<dyn FnMut(web_sys::Event)>::new(|e: web_sys::Event| e.prevent_default());
            if canvas.add_event_listener_with_callback("contextmenu", menu.as_ref().unchecked_ref()).is_ok() { menu.forget(); }
        }
        let hear = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(|e: web_sys::MouseEvent| {
            if !locked() { return; }
            let (x, y) = STEADY.with_borrow_mut(|s| s.take(e.movement_x() as f32, e.movement_y() as f32));
            MOVED.set((MOVED.get().0 + x, MOVED.get().1 + y));
        });
        // While it is on its way down the page, before anyone can stop it.
        let _ = w.add_event_listener_with_callback_and_bool("pointermove", hear.as_ref().unchecked_ref(), true);
        hear.forget();
    }
    /// How far it has gone since this was last asked.
    pub fn moved() -> (f32, f32) { MOVED.replace((0., 0.)) }

    /// Asks for the mouse as the hand moves it, or as the system bends it where that is all there is.
    pub fn lock() {
        let Some(canvas) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("game")) else { return };
        STEADY.set(Steady::default());
        let raw = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&raw, &"unadjustedMovement".into(), &JsValue::TRUE);
        let Some(ask) = js_sys::Reflect::get(&canvas, &"requestPointerLock".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok()) else { return };
        // Older browsers answer nothing, and take no wishes either.
        let Some(answer) = ask.call1(&canvas, &raw).ok().and_then(|p| p.dyn_into::<js_sys::Promise>().ok()) else { return };
        wasm_bindgen_futures::spawn_local(async move {
            let Err(why) = wasm_bindgen_futures::JsFuture::from(answer).await else { return };
            let why = js_sys::Reflect::get(&why, &"name".into()).ok().and_then(|n| n.as_string());
            if why.as_deref() != Some("NotSupportedError") { return; }
            if let Some(p) = ask.call0(&canvas).ok().and_then(|p| p.dyn_into::<js_sys::Promise>().ok()) { let _ = wasm_bindgen_futures::JsFuture::from(p).await; }
        });
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::{listen, lock, moved};

#[cfg(test)]
mod tests {
    use super::*;
    fn run(moves: &[f32]) -> f32 { let mut s = Steady::default(); moves.iter().map(|x| s.take(*x, 0.).0).sum() }

    #[test]
    fn a_lone_jump_is_dropped_and_a_flick_is_not() {
        assert_eq!(run(&[4., 5., -620., 6., 5.]), 20., "off to one side");
        assert_eq!(run(&[4., 5., 620., -615., 5.]), 14., "and back again");
        assert_eq!(run(&[4., 5., 400., 700., 650., 90.]), 1849., "a real flick loses nothing");
        assert_eq!(run(&[30., 60., 110., 170., 240., 200., 80.]), 890., "nor does one that builds up");
    }
}
