//! Development builds only. The receiver owns storage and the retention limit.
//! No save contents, arbitrary text, addresses or input characters in the stream.
use crate::game::Game;
use crate::output::Output;
use gem_render::{Frame, Renderer};
use gem_ui::{Action, Device, Press};
use web_time::Instant;

#[cfg(target_arch = "wasm32")]
mod startup {
    use std::cell::RefCell;
    use std::fmt::Write;
    use web_sys::Performance;

    const LIMIT: usize = 8192;
    struct Trace {
        clock: Performance,
        first_figures: Option<f64>,
        spans: Vec<(&'static str, f64, f64)>,
        truncated: bool,
    }
    thread_local! { static ACTIVE: RefCell<Option<Trace>> = const { RefCell::new(None) }; }

    pub(crate) fn start(clock: Performance) {
        ACTIVE.with(|trace| *trace.borrow_mut() = Some(Trace { clock, first_figures: None, spans: Vec::new(), truncated: false }));
        gem_matter::startup::listen(begin, end);
    }

    fn begin() -> f64 { ACTIVE.with(|trace| trace.borrow().as_ref().map_or(0., |t| t.clock.now())) }

    fn end(work: &'static str, at: f64) {
        ACTIVE.with(|trace| {
            let mut trace = trace.borrow_mut();
            let Some(t) = trace.as_mut() else { return };
            if t.spans.len() >= LIMIT { t.truncated = true; return; }
            t.spans.push((work, at, t.clock.now() - at));
        });
    }

    pub(crate) fn first_figures() {
        ACTIVE.with(|trace| {
            let mut trace = trace.borrow_mut();
            if let Some(t) = trace.as_mut() && t.first_figures.is_none() && gem_matter::FIRST.iter().copied().all(gem_matter::is_made) {
                t.first_figures = Some(t.clock.now());
            }
        });
    }

    /// Read and stop the optional startup clock from the diagnostics page.
    #[wasm_bindgen::prelude::wasm_bindgen]
    pub fn take_startup_timing() -> String {
        gem_matter::startup::stop();
        let Some(trace) = ACTIVE.with(|trace| trace.borrow_mut().take()) else { return "null".into() };
        let first = trace.first_figures.map_or_else(|| "null".into(), |ms| format!("{ms:.3}"));
        let mut out = format!(r#"{{"firstFiguresMs":{first},"truncated":{},"spans":["#, trace.truncated);
        for (i, (work, at, ms)) in trace.spans.iter().enumerate() {
            if i > 0 { out.push(','); }
            let _ = write!(out, r#"{{"work":{work:?},"at":{at:.3},"ms":{ms:.3}}}"#);
        }
        out.push_str("]}");
        out
    }
}
#[cfg(target_arch = "wasm32")]
pub(crate) use startup::{first_figures as first_startup_figures, start as start_startup_timing};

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
            ReadyItem(_) => "ReadyItem", UseItem(_) => "UseItem", Toss(_) => "Toss", Swap(..) => "Swap", Pack(..) => "Pack", WearPack => "WearPack", Equip(_) => "Equip", Guess(_) => "Guess",
            EquipIn(..) => "EquipIn", AssignLoadout(..) => "AssignLoadout", AssignBack(..) => "AssignBack", SheathLoadout => "SheathLoadout", Unarmed => "Unarmed", ReadySupport(..) => "ReadySupport", ChooseFind(..) => "ChooseFind",
            Share(_) => "Share", Locker(_) => "Locker", ToLocker => "ToLocker", Strap(_) => "Strap", LayArm(_) => "LayArm", StowArm(_) => "StowArm", ThrowArm => "ThrowArm",
            FaceCrown => "FaceCrown", ContinueCycle => "ContinueCycle", ClimbOut => "ClimbOut",
            ClearRecords { .. } => "ClearRecords", SettingsChanged => "SettingsChanged", Told(_) => "Told",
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
