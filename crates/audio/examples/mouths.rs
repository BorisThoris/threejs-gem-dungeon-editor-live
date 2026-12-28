//! Everybody who makes a noise with a throat, into files, dry: `cargo run --release -p gem_audio --example mouths -- <folder>`.
//! First a hum, a grunt, two syllables; then phrases, in each mood; then the cries. `list.tsv` says which is which.
use gem_audio::babble::{Words, speak};
use gem_audio::cry::{Sung, alone};
use gem_audio::dsp::BLOCK;
use gem_audio::throat::{Feels, Throat};
use gem_audio::tube::{Pose, REST, Track, Tube};
use gem_matter::Figure;
use std::{fs, path::Path, time::Instant};

const SR: f32 = 48000.;
fn save(dir: &Path, name: &str, s: &[f32]) {
    let mut b = b"RIFF".to_vec();
    b.extend((36 + s.len() as u32 * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    for x in [16u32, 0x1_0001, SR as u32, SR as u32 * 2, 0x10_0002] { b.extend(x.to_le_bytes()); }
    b.extend(b"data");
    b.extend((s.len() as u32 * 2).to_le_bytes());
    for x in s { b.extend(((x.clamp(-1., 1.) * 32767.) as i16).to_le_bytes()); }
    fs::write(dir.join(format!("{name}.wav")), b).unwrap();
}
fn sing(track: &Track, t: &Throat) -> Vec<f32> {
    let (mut v, mut out) = (Tube::new(SR), vec![]);
    v.begin(0., t, 5);
    while !v.done(track) { let mut b = [0.; BLOCK]; v.run(track, t, &mut b); out.extend(b); }
    out
}
fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    let dir = Path::new(&dir);
    fs::create_dir_all(dir).unwrap();
    let mut track = Box::new(Track::default());
    let (mut list, mut secs, from) = (String::new(), 0., Instant::now());
    let mut put = |name: String, what: &str, s: Vec<f32>| { secs += s.len() as f32 / SR; save(dir, &name, &s); list += &format!("{name}\t{what}\n"); };
    let who = [("man", Figure::Smith), ("bonehand", Figure::Bonehand), ("golem", Figure::Golem), ("slime", Figure::Slime), ("prism", Figure::Prism), ("shopkeeper", Figure::Shopkeeper), ("rat", Figure::Rat)];
    for (i, (name, f)) in who.into_iter().enumerate() {
        let t = Throat::of(f, None, 3 + i as u32).speaking();
        println!("{name} {t:?}");
        track.clear();
        let hum = Pose { loud: 0.8, tense: 0.6, lips: 0.02, nose: 1., ..REST };
        for (at, note, loud) in [(0., -1., 0.), (0.1, 0., 0.8), (0.5, 1.5, 0.9), (0.9, -1., 0.8), (1.2, -4., 0.)] { track.key(at, Pose { note, loud, ..hum }); }
        put(format!("{name}_1_hum"), "a hum", sing(&track, &t));
        put(format!("{name}_2_grunt"), "a grunt", alone(Sung::Hurt, &t, SR, 4));
        for (n, text) in [("3_two", "Hello."), ("4_calm", "Dry wood, then damp, then green. Never the other way about."), ("5_asks", "Did you hear that?"), ("6_shout", "Water, Four! Get in it!")] {
            let shouts = n == "6_shout";
            let t = t.feels(Feels { raised: if shouts { 0.8 } else { 0. }, ..Feels::default() }).speaking();
            speak(&mut track, &Words::new(text), &t, f32::MAX);
            put(format!("{name}_{n}"), text, sing(&track, &t));
        }
        let text = "Somebody is in here with us.";
        for (n, f) in [("7_afraid", Feels { afraid: 1., ..Feels::default() }), ("8_low", Feels { raised: -0.8, ..Feels::default() }), ("9_hurt", Feels { hurt: 1., tired: 0.6, ..Feels::default() })] {
            let t = t.feels(f).speaking();
            speak(&mut track, &Words::new(text), &t, f32::MAX);
            put(format!("{name}_{n}"), text, sing(&track, &t));
        }
    }
    for (name, f, all) in [("rat", Figure::Rat, vec![Sung::Squeak, Sung::Hurt, Sung::Dying]), ("toad", Figure::Toad, vec![Sung::Croak]), ("bat", Figure::Bat, vec![Sung::Squeak, Sung::Giggle]), ("harrier", Figure::Harrier, vec![Sung::Shriek, Sung::Stoop, Sung::Dying]),
        ("warden", Figure::Warden, vec![Sung::Roar, Sung::Growl, Sung::Bark, Sung::Dying]), ("golem", Figure::Golem, vec![Sung::Call, Sung::Bark, Sung::Dying]), ("husk", Figure::Husk, vec![Sung::Moan]), ("reaper", Figure::Reaper, vec![Sung::Wail, Sung::Shriek]),
        ("cutpurse", Figure::Cutpurse, vec![Sung::Giggle, Sung::Yelp]), ("slime", Figure::Slime, vec![Sung::Call, Sung::Bark]), ("bonehand", Figure::Bonehand, vec![Sung::Growl, Sung::Hurt, Sung::Dying]), ("delver", Figure::Vagrant, vec![Sung::Hurt, Sung::Cough, Sung::Dying])] {
        let t = Throat::of(f, None, 1);
        for c in all { put(format!("cry_{name}_{c:?}").to_lowercase(), "", alone(c, &t, SR, 3)); }
    }
    fs::write(dir.join("list.tsv"), list).unwrap();
    println!("{secs:.0} s of sound; one throat costs {:.2} % of a core", from.elapsed().as_secs_f32() / secs * 100.);
}
