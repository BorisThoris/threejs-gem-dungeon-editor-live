//! Development builds only. The receiver owns storage and the retention limit.
//! No save contents, arbitrary text, addresses or input characters in the stream.
use crate::game::Game;
use crate::output::Output;
use gem_render::{Frame, Renderer};
use gem_ui::{Action, Device, Press};
use web_time::Instant;

#[derive(Default)]
pub(crate) struct Evidence {
    pub tick: u64,
    pub steps: u32,
    pub actions: Vec<&'static str>,
    pub consumed: bool,
    pub session: Option<(usize, u32, u32, Option<(u32, u64)>)>,
}

impl Evidence {
    pub fn begin(&mut self) {
        self.actions.clear();
        self.steps = 0;
        self.consumed = false;
        self.session = None;
    }
    pub fn action(&mut self, a: &Action) {
        use Action::*;
        self.actions.push(match a {
            Start { .. } => "Start", Resume => "Resume", Pause(true) => "Pause", Pause(false) => "Unpause",
            Quit => "Quit", Exit => "Exit", Work(_) => "Work", Bench(_) => "Bench", Practice => "Practice",
            UseItem(_) => "UseItem", Toss(_) => "Toss", Swap(..) => "Swap", Pack(..) => "Pack", WearPack => "WearPack", Equip(_) => "Equip", Guess(_) => "Guess",
            FaceCrown => "FaceCrown", ContinueCycle => "ContinueCycle", ClimbOut => "ClimbOut",
            ClearRecords => "ClearRecords", SettingsChanged => "SettingsChanged", Told(_) => "Told",
            Sound(_) => "Sound", Which { .. } => "Which", Today => "Today", Visit(_) => "Visit", Party(_) => "Party",
        });
    }
}

pub(crate) struct Recorder {
    pub fault: Option<String>,
    zero: Instant,
    #[cfg(not(target_arch = "wasm32"))]
    file: Option<std::io::BufWriter<std::fs::File>>,
}

impl Recorder {
    pub fn new(fault: Option<String>) -> Self {
        Self { fault, zero: Instant::now(),
            #[cfg(not(target_arch = "wasm32"))]
            file: std::env::var_os("GEM_DIAGNOSTICS").map(|path| std::io::BufWriter::new(
                std::fs::File::create_new(path).expect("a new diagnostics file"))),
        }
    }

    pub fn injected(&mut self) -> Option<Frame> {
        match self.fault.as_deref()? {
            "lost-loop" => Some(Frame::Lost),
            "timeout" => { self.fault = None; Some(Frame::Timeout) }
            "lost" => { self.fault = None; Some(Frame::Lost) }
            "device" => Some(Frame::DeviceLost),
            _ => None,
        }
    }

    pub fn frame(&mut self, g: &Game, gfx: &Renderer, o: &Output, result: Frame, p: Press, device: Device,
                 ui: (f32, f32), sampled: bool, locked: bool, start: Instant, render: Instant) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.file.is_none() { return; }
        let e = &g.evidence;
        let peer = e.session.map_or_else(|| "null".into(), |(seat, at, corrections, mark)| {
            let hash = mark.map_or_else(|| "null".into(), |(tick, sum)| format!(r#"{{"tick":{tick},"sum":"{sum:016x}"}}"#));
            format!(r#"{{"seat":{seat},"tick":{at},"corrections":{corrections},"mark":{hash}}}"#)
        });
        let (x, y) = p.pointer.unwrap_or((-1., -1.));
        let adapter = gfx.adapter();
        let name: String = adapter.name.chars().filter(|c| c.is_ascii_alphanumeric() || " .()-_".contains(*c)).take(100).collect();
        let position = g.world.as_ref().map_or_else(|| "null".into(), |w| format!("[{},{},{}]", w.player.x, w.player.y, w.depth));
        let end = Instant::now();
        let row = format!(concat!(r#"{{"schema":1,"kind":"frame","attempt":{},"submitted":{},"windows":{},"generation":{},"outcome":"{:?}","#,
            r#""at_us":{},"game_us":{},"render_us":{},"backend":"{:?}","adapter":"{}","tick":{},"steps":{},"peer":{},"position":{},"actions":{:?},"#,
            r#""ui":[{},{}],"pointer":[{},{}],"device":"{:?}","down":{},"up":{},"accept":{},"back":{},"lock":{},"attack":{},"consumed":{},"#,
            r#""quads":{},"preparing":{},"paused":{},"alpha":{},{} }}"#),
            o.attempts, o.submitted, o.windows, o.generation, result,
            start.saturating_duration_since(self.zero).as_micros(), render.duration_since(start).as_micros(), end.duration_since(render).as_micros(),
            adapter.backend, name, e.tick, e.steps, peer, position, e.actions,
            ui.0, ui.1, x, y, device, p.down_now, p.up_now, p.accept, p.back, locked, sampled, e.consumed,
            g.out.quads.len(), gfx.preparing(), g.paused, g.alpha, g.ui.diagnostic_layout());
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::{JsCast, JsValue};
            let global = js_sys::global();
            if let Ok(f) = js_sys::Reflect::get(&global, &JsValue::from_str("__etherFrame"))
                && let Some(f) = f.dyn_ref::<js_sys::Function>() { let _ = f.call1(&global, &row.into()); }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(file) = &mut self.file {
            use std::io::Write;
            if o.attempts > 16384 { let _ = writeln!(file, r#"{{"kind":"truncated"}}"#); self.file = None; return; }
            if let Err(error) = writeln!(file, "{row}").and_then(|_| if o.attempts % 30 == 0 { file.flush() } else { Ok(()) }) {
                eprintln!("Stopped recording game diagnostics: {error}");
                self.file = None;
            }
        }
    }
}
