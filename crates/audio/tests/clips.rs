//! Recordings read at any speed, without a click and to their end.

use gem_audio::clips::{Clip, Head, PLAY, Play, read};
use gem_audio::dsp::BLOCK;

const SR: f32 = 48000.;
/// A tone of so many turns a second, as somebody might have recorded it.
fn tone(hz: f32, rate: f32, seconds: f32) -> Clip {
    let of: Vec<i16> = (0..(rate * seconds) as usize).map(|i| ((i as f32 * hz / rate * std::f32::consts::TAU).sin() * 16000.) as i16).collect();
    Clip { of: Vec::leak(of), rate }
}
fn heard(clip: Clip, p: Play) -> Vec<f32> {
    let (mut h, mut out) = (Head::new(clip, p, SR), vec![]);
    while !h.done() { let mut b = [0.; BLOCK]; h.run(&mut b); out.extend(b); assert!(out.len() < 48000 * 30, "it never ends"); }
    out
}
fn turns(x: &[f32]) -> usize { x.windows(2).filter(|w| w[0] <= 0. && w[1] > 0.).count() }

#[test]
fn a_clip_sounds_the_same_whatever_rate_it_was_recorded_at() {
    for rate in [16000., 22050., 44100., 96000.] {
        let x = heard(tone(500., rate, 0.5), PLAY);
        assert!((turns(&x) as i32 - 250).abs() <= 2, "{} turns of a tone recorded at {rate}", turns(&x));
        assert!((x.len() as f32 / SR - 0.5).abs() < 0.002);
    }
}
#[test]
fn a_clip_read_twice_as_fast_is_an_octave_up_and_half_as_long() {
    let c = tone(500., 44100., 0.5);
    for speed in [0.5, 2., 3.7] {
        let x = heard(c, Play { speed, ..PLAY });
        assert!((x.len() as f32 / SR - 0.5 / speed).abs() < 0.002 && (turns(&x) as i32 - 250).abs() <= 2, "at {speed}: {} turns in {} samples", turns(&x), x.len());
    }
}
#[test]
fn a_clip_comes_in_and_goes_out_without_a_click() {
    // The worst there is: all of it as far from nought as it goes.
    let c = Clip { of: Vec::leak(vec![30000i16; 9600]), rate: SR };
    let x = heard(c, Play { rise: 0.005, fall: 0.005, start: 0.05, ..PLAY });
    let step = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(x[0].abs(), f32::max);
    assert!(step < 0.01, "a step of {step}");
    let mut h = Head::new(c, PLAY, SR);
    let mut x = vec![];
    for i in 0..60 { let mut b = [0.; BLOCK]; if i == 20 { h.stop(0.01); } h.run(&mut b); x.extend(b); }
    assert!(h.done() && x.windows(2).all(|w| (w[1] - w[0]).abs() < 0.03), "stopped in the middle");
}
#[test]
fn a_clip_waits_starts_and_lasts_as_it_is_told() {
    let c = tone(500., SR, 0.5);
    let x = heard(c, Play { wait: 0.1, start: 0.2, lasts: 0.05, ..PLAY });
    let first = x.iter().position(|x| x.abs() > 0.).unwrap_or(0) as f32 / SR;
    let last = x.iter().rposition(|x| x.abs() > 0.).unwrap_or(0) as f32 / SR;
    assert!((first - 0.1).abs() < 0.001 && (last - 0.15).abs() < 0.001, "from {first} to {last}");
}
#[test]
fn a_clip_read_with_nonsense_ends_and_harms_nobody() {
    let c = tone(500., SR, 0.05);
    for bad in [f32::NAN, f32::INFINITY, -5., 0., 1e30] {
        for p in [Play { speed: bad, ..PLAY }, Play { gain: bad, ..PLAY }, Play { rise: bad, ..PLAY }, Play { fall: bad, ..PLAY }, Play { start: bad, ..PLAY }, Play { lasts: bad, ..PLAY }] {
            for c in [c, Clip::NONE] { assert!(heard(c, p).iter().all(|x| x.is_finite() && x.abs() < 17.), "{p:?}"); }
        }
    }
    assert!(Head::IDLE.done());
}
#[test]
fn a_recording_is_unpacked_from_its_file_and_a_broken_one_is_refused() {
    let mut f: Vec<u8> = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
    f.extend(44100u32.to_le_bytes());
    f.extend((44100u32 * 4).to_le_bytes());
    f.extend([4, 0, 16, 0]);
    // Something nobody asked for, of an odd length, lies in between.
    f.extend(b"LIST\x03\0\0\0abc\0data\x08\0\0\0");
    for s in [100i16, 300, -100, -300] { f.extend(s.to_le_bytes()); }
    assert_eq!(read(&f), Some((vec![200, -200], 44100.)));
    // A file may be cut short anywhere.
    for n in 0..f.len() { if let Some((x, _)) = read(&f[..n]) { assert!(x.len() < 2); } }
}
