//! Which of a browser's two ways to the graphics card is taken, and what happens when the browser takes it away again.

use wgpu::Backends;

/// What to ask for, one after another until a canvas can be had. `?webgl` and `?webgpu` allow only the one.
///
/// Android is asked for WebGL 2 first. Measured on one tablet (RT7, Mali-G57 MC3, Chrome 159, 23 December 2026), the same room
/// twice each way by turns: 13.6 and 13.5 frames a second on WebGPU, 24.6 and 24.5 on WebGL 2, with half the work for the
/// processor. Nowhere else has it been compared on a weak card, so everywhere else WebGPU still goes first.
pub fn ways(agent: &str, webgl: bool, webgpu: bool) -> Vec<Backends> {
    if webgl { return vec![Backends::GL]; }
    if webgpu { return vec![Backends::BROWSER_WEBGPU]; }
    if agent.contains("Android") { return vec![Backends::GL, Backends::BROWSER_WEBGPU]; }
    vec![Backends::BROWSER_WEBGPU | Backends::GL]
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::Cell;
    use std::sync::Arc;
    use wasm_bindgen::{JsCast, closure::Closure};
    use web_sys::WebGl2RenderingContext as Gl;
    use winit::window::Window;

    /// The first way that gives the canvas something to draw on. A canvas that was refused one kind can still be given the other.
    pub async fn open(window: &Arc<Window>, webgl: bool, webgpu: bool) -> (wgpu::Instance, Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError>) {
        let agent = web_sys::window().and_then(|w| w.navigator().user_agent().ok()).unwrap_or_default();
        let mut left = super::ways(&agent, webgl, webgpu).into_iter();
        loop {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = left.next().unwrap_or(wgpu::Backends::GL);
            let instance = wgpu::util::new_instance_with_webgpu_detection(desc).await;
            let surface = instance.create_surface(window.clone());
            if surface.is_ok() || left.len() == 0 { return (instance, surface); }
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    pub enum Card { Here, /// Taken away: nothing made on it is worth anything any more.
        Gone, /// Given back, empty.
        Back }
    thread_local! { static CARD: Cell<Card> = const { Cell::new(Card::Here) }; }
    pub fn card() -> Card { CARD.get() }
    /// How long the card takes for a picture, asked now and then. WebGL 2 can tell where the browser lets it; WebGPU tells the renderer itself.
    pub struct Clock { gl: Option<Gl>, asked: Option<web_sys::WebGlQuery>, open: bool, wait: u32 }
    const ELAPSED: u32 = 0x88BF; // TIME_ELAPSED_EXT
    const DISJOINT: u32 = 0x8FBB; // GPU_DISJOINT_EXT: the card changed its beat, and what was measured is worth nothing.
    /// Pictures after which an answer is no longer waited for.
    const LOST: u32 = 600;
    impl Clock {
        /// Of the canvas that is drawn on. Once there is a renderer: whoever asks a canvas for a kind first decides which it has.
        pub fn new() -> Clock {
            let gl = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("game")).and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
                .and_then(|c| c.get_context("webgl2").ok().flatten()).and_then(|g| g.dyn_into::<Gl>().ok())
                .filter(|g| g.get_extension("EXT_disjoint_timer_query_webgl2").ok().flatten().is_some());
            Clock { gl, asked: None, open: false, wait: 0 }
        }
        /// Before a picture. Returns the milliseconds of the last one that was asked about, once they are known.
        pub fn begin(&mut self) -> Option<f32> {
            let gl = self.gl.as_ref()?;
            let mut ms = None;
            if let Some(q) = &self.asked && gl.get_query_parameter(q, Gl::QUERY_RESULT_AVAILABLE).as_bool() == Some(true) {
                let broken = gl.get_parameter(DISJOINT).is_ok_and(|v| v.as_bool() == Some(true));
                ms = gl.get_query_parameter(q, Gl::QUERY_RESULT).as_f64().filter(|_| !broken).map(|n| (n / 1e6) as f32);
                gl.delete_query(Some(q));
                self.asked = None;
            }
            self.wait += 1;
            if self.wait > LOST && let Some(q) = self.asked.take() { gl.delete_query(Some(&q)); }
            if self.wait >= 10 && self.asked.is_none() && let Some(q) = gl.create_query() { gl.begin_query(ELAPSED, &q); (self.asked, self.open, self.wait) = (Some(q), true, 0); }
            ms
        }
        /// And after it.
        pub fn end(&mut self) { if let (true, Some(gl)) = (std::mem::take(&mut self.open), &self.gl) { gl.end_query(ELAPSED); } }
    }
    /// Everything is being made anew.
    pub fn taken() { CARD.set(Card::Here); }

    /// Starts hearing when the canvas loses its card and gets it back, as phones do with pages that were out of sight. Once, for
    /// the life of the page. Only WebGL tells the canvas.
    pub fn listen() {
        let Some(canvas) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("game")) else { return };
        for (name, to) in [("webglcontextlost", Card::Gone), ("webglcontextrestored", Card::Back)] {
            // Unless the event is stopped, the browser never gives it back.
            let hear = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| { e.prevent_default(); CARD.set(to); });
            let _ = canvas.add_event_listener_with_callback(name, hear.as_ref().unchecked_ref());
            hear.forget();
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::{Card, Clock, card, listen, open, taken};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_goes_by_webgl_first_and_the_address_has_the_last_word() {
        let tablet = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";
        let desk = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";
        assert_eq!(ways(tablet, false, false), [Backends::GL, Backends::BROWSER_WEBGPU]);
        assert_eq!(ways(desk, false, false), [Backends::BROWSER_WEBGPU | Backends::GL]);
        for agent in [tablet, desk, ""] {
            assert_eq!(ways(agent, true, false), [Backends::GL]);
            assert_eq!(ways(agent, false, true), [Backends::BROWSER_WEBGPU]);
        }
    }
}
