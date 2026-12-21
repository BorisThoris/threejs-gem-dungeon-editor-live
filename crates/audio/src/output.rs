//! The loudspeaker, if there is one. Everything that can go wrong here ends in silence and never in a panic.

use crate::mixer::{Audio, Cmd};
use crate::queue::{Rx, Tx, queue};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub struct Output { _stream: cpal::Stream, pub tx: Tx<Cmd>, dead: Arc<AtomicBool> }
impl Output {
    /// On the web this must be called from a click or a key press, or the browser keeps it silent.
    pub fn open(seed: u32) -> Option<Output> {
        let device = cpal::default_host().default_output_device()?;
        let chosen = device.default_output_config().ok()?;
        let format = chosen.sample_format();
        #[allow(unused_mut)]
        let mut config: StreamConfig = chosen.into();
        // The web mixes on the page's own thread: enough in hand to ride out a slow frame, little enough that a
        // footstep still belongs to the foot.
        #[cfg(target_arch = "wasm32")]
        { config.buffer_size = cpal::BufferSize::Fixed(1536); }
        let (tx, rx) = queue(256);
        let dead = Arc::new(AtomicBool::new(false));
        let audio = Audio::new(config.sample_rate as f32, seed);
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, config, audio, rx, dead.clone()),
            SampleFormat::I16 => build::<i16>(&device, config, audio, rx, dead.clone()),
            SampleFormat::I32 => build::<i32>(&device, config, audio, rx, dead.clone()),
            SampleFormat::U16 => build::<u16>(&device, config, audio, rx, dead.clone()),
            SampleFormat::F64 => build::<f64>(&device, config, audio, rx, dead.clone()),
            _ => None,
        }?;
        stream.play().ok()?;
        Some(Output { _stream: stream, tx, dead })
    }
    /// The device was unplugged or changed under us.
    pub fn lost(&self) -> bool { self.dead.load(Relaxed) }
}

fn build<S: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mut audio: Audio, mut rx: Rx<Cmd>, dead: Arc<AtomicBool>) -> Option<cpal::Stream> {
    let channels = config.channels.max(1) as usize;
    let mut pair = [0f32; 512];
    device.build_output_stream(config, move |out: &mut [S], _: &cpal::OutputCallbackInfo| {
        while let Some(c) = rx.pop() { audio.apply(c); }
        for part in out.chunks_mut(channels * pair.len() / 2) {
            let frames = part.len() / channels;
            let pair = &mut pair[..frames * 2];
            audio.render(pair);
            for (frame, p) in part.chunks_mut(channels).zip(pair.chunks(2)) {
                if channels == 1 { frame[0] = S::from_sample((p[0] + p[1]) * 0.5); continue; }
                // Front left and right; any further speakers stay out of it.
                for (c, o) in frame.iter_mut().enumerate() { *o = S::from_sample(if c < 2 { p[c] } else { 0. }); }
            }
        }
    }, move |e: cpal::Error| {
        use cpal::ErrorKind::*;
        // A dropout heals by itself; anything else means opening the device again.
        if !matches!(e.kind(), Xrun | RealtimeDenied) { dead.store(true, Relaxed); }
    }, None).ok()
}
